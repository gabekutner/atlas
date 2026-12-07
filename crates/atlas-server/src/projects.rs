use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const REMEMBERED_FOR: Duration = Duration::from_secs(60);
const CONNECTIONS: u32 = 5;
const ID_BYTES: usize = 8;
const SECRET_BYTES: usize = 32;

const TABLE: &str = "
CREATE TABLE IF NOT EXISTS projects (
	id text PRIMARY KEY,
	name text NOT NULL,
	key_hash text NOT NULL UNIQUE,
	secret text NOT NULL,
	created timestamptz NOT NULL DEFAULT now()
)";

const COLUMNS: [&str; 3] = [
	"ALTER TABLE projects ADD COLUMN IF NOT EXISTS account text",
	"ALTER TABLE projects ADD COLUMN IF NOT EXISTS key_created timestamptz NOT NULL DEFAULT now()",
	"ALTER TABLE projects ADD COLUMN IF NOT EXISTS secret_created timestamptz NOT NULL DEFAULT now()",
];

const OWNED: &str = "
SELECT id, name, secret,
	to_char(created AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
	to_char(key_created AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'),
	to_char(secret_created AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')
FROM projects WHERE account = $1";

pub struct Projects {
	database: Option<PgPool>,
	remembered: Mutex<HashMap<String, Remembered>>,
}

#[derive(Debug)]
pub struct Project {
	pub id: String,
	pub secret: String,
}

pub struct Created {
	pub id: String,
	pub key: String,
	pub secret: String,
}

#[derive(Debug)]
pub struct Owned {
	pub id: String,
	pub name: String,
	pub secret: String,
	pub created: String,
	pub key_created: String,
	pub secret_created: String,
}

type Row = (String, String, String, String, String, String);
type Change<'a> = sqlx::query::Query<'a, sqlx::Postgres, sqlx::postgres::PgArguments>;

struct Remembered {
	project: Arc<Project>,
	at: Instant,
}

impl Projects {
	pub async fn connect(address: &str) -> Result<Projects, sqlx::Error> {
		let database = PgPoolOptions::new().max_connections(CONNECTIONS).connect(address).await?;
		sqlx::query(TABLE).execute(&database).await?;

		for column in COLUMNS {
			sqlx::query(column).execute(&database).await?;
		}

		Ok(Projects { database: Some(database), remembered: Mutex::new(HashMap::new()) })
	}

	pub fn database(&self) -> Result<&PgPool, sqlx::Error> {
		self.database.as_ref().ok_or(sqlx::Error::PoolClosed)
	}

	pub async fn create(&self, name: &str, account: Option<&str>) -> Result<Created, sqlx::Error> {
		let (id, key) = (format!("prj_{}", random(ID_BYTES)), new_key());
		let secret = random(SECRET_BYTES);
		let insert = "INSERT INTO projects (id, name, key_hash, secret, account) VALUES ($1, $2, $3, $4, $5)";

		sqlx::query(insert)
			.bind(&id)
			.bind(name)
			.bind(hashed(&key))
			.bind(&secret)
			.bind(account)
			.execute(self.database()?)
			.await?;

		Ok(Created { id, key, secret })
	}

	pub async fn owned(&self, account: &str) -> Result<Vec<Owned>, sqlx::Error> {
		let rows: Vec<Row> = sqlx::query_as(&format!("{OWNED} ORDER BY created"))
			.bind(account)
			.fetch_all(self.database()?)
			.await?;

		Ok(rows.into_iter().map(owned_of).collect())
	}

	pub async fn owned_one(&self, account: &str, id: &str) -> Result<Option<Owned>, sqlx::Error> {
		let row: Option<Row> = sqlx::query_as(&format!("{OWNED} AND id = $2"))
			.bind(account)
			.bind(id)
			.fetch_optional(self.database()?)
			.await?;

		Ok(row.map(owned_of))
	}

	pub async fn rename(&self, account: &str, id: &str, name: &str) -> Result<bool, sqlx::Error> {
		let renaming = "UPDATE projects SET name = $3 WHERE account = $1 AND id = $2";

		self.changed(sqlx::query(renaming).bind(account).bind(id).bind(name), id).await
	}

	pub async fn delete(&self, account: &str, id: &str) -> Result<bool, sqlx::Error> {
		let deleting = "DELETE FROM projects WHERE account = $1 AND id = $2";

		self.changed(sqlx::query(deleting).bind(account).bind(id), id).await
	}

	pub async fn rekey(&self, account: &str, id: &str) -> Result<Option<String>, sqlx::Error> {
		let key = new_key();
		let rekeying =
			"UPDATE projects SET key_hash = $3, key_created = now() WHERE account = $1 AND id = $2";
		let rekeyed = sqlx::query(rekeying).bind(account).bind(id).bind(hashed(&key));

		Ok(self.changed(rekeyed, id).await?.then_some(key))
	}

	pub async fn resecret(&self, account: &str, id: &str) -> Result<Option<String>, sqlx::Error> {
		let secret = random(SECRET_BYTES);
		let changing = "UPDATE projects SET secret = $3, secret_created = now() WHERE account = $1 AND id = $2";
		let changed = sqlx::query(changing).bind(account).bind(id).bind(&secret);

		Ok(self.changed(changed, id).await?.then_some(secret))
	}

	async fn changed(&self, change: Change<'_>, id: &str) -> Result<bool, sqlx::Error> {
		let changed = change.execute(self.database()?).await?.rows_affected() > 0;
		self.remembered.lock().expect("no holder panics").retain(|_, r| r.project.id != id);

		Ok(changed)
	}

	pub async fn keyed(&self, key: &str) -> Result<Option<Arc<Project>>, sqlx::Error> {
		self.found("key_hash", &hashed(key)).await
	}

	pub async fn named(&self, id: &str) -> Result<Option<Arc<Project>>, sqlx::Error> {
		self.found("id", id).await
	}

	async fn found(
		&self,
		column: &'static str,
		value: &str,
	) -> Result<Option<Arc<Project>>, sqlx::Error> {
		let name = format!("{column}:{value}");

		if let Some(project) = self.recalled(&name) {
			return Ok(Some(project));
		}

		let Some(database) = &self.database else {
			return Ok(None);
		};

		let row: Option<(String, String)> =
			sqlx::query_as(&format!("SELECT id, secret FROM projects WHERE {column} = $1"))
				.bind(value)
				.fetch_optional(database)
				.await?;

		Ok(row.map(|(id, secret)| self.remember(name, Project { id, secret })))
	}

	fn recalled(&self, name: &str) -> Option<Arc<Project>> {
		let remembered = self.remembered.lock().expect("no holder panics");
		let recent = remembered.get(name).filter(|r| r.at.elapsed() < REMEMBERED_FOR);

		recent.map(|r| Arc::clone(&r.project))
	}

	fn remember(&self, name: String, project: Project) -> Arc<Project> {
		let project = Arc::new(project);
		let remembered = Remembered { project: Arc::clone(&project), at: Instant::now() };
		self.remembered.lock().expect("no holder panics").insert(name, remembered);

		project
	}

	#[cfg(test)]
	pub fn fixed(id: &str, key: &str, secret: &str) -> Projects {
		let projects = Projects { database: None, remembered: Mutex::new(HashMap::new()) };

		for name in [format!("key_hash:{}", hashed(key)), format!("id:{id}")] {
			projects.remember(name, Project { id: id.to_string(), secret: secret.to_string() });
		}

		projects
	}
}

fn owned_of((id, name, secret, created, key_created, secret_created): Row) -> Owned {
	Owned { id, name, secret, created, key_created, secret_created }
}

fn new_key() -> String {
	format!("atlas_{}", random(SECRET_BYTES))
}

pub fn hashed(key: &str) -> String {
	hex(&Sha256::digest(key.as_bytes()))
}

pub fn random(bytes: usize) -> String {
	let mut data = vec![0; bytes];
	getrandom::fill(&mut data).expect("the system can give random bytes");

	hex(&data)
}

fn hex(data: &[u8]) -> String {
	data.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::testing::Postgres;

	#[tokio::test]
	async fn a_project_only_in_memory_is_found_by_its_key_and_its_id() {
		let projects = Projects::fixed("prj_test", "key", "secret");

		assert_eq!(projects.keyed("key").await.unwrap().unwrap().id, "prj_test");
		assert_eq!(projects.named("prj_test").await.unwrap().unwrap().secret, "secret");
		assert!(projects.keyed("other").await.unwrap().is_none());
	}

	#[tokio::test]
	async fn a_created_project_is_found_by_its_key_and_its_id() {
		let Some(postgres) = Postgres::start() else { return };
		let projects = Projects::connect(&postgres.address).await.unwrap();
		let created = projects.create("acme", None).await.unwrap();
		let again = Projects::connect(&postgres.address).await.unwrap();

		assert_eq!(again.keyed(&created.key).await.unwrap().unwrap().id, created.id);
		assert_eq!(again.named(&created.id).await.unwrap().unwrap().secret, created.secret);
		assert!(again.keyed("atlas_wrong").await.unwrap().is_none());
		assert!(again.named(&created.key).await.unwrap().is_none());
	}

	#[tokio::test]
	async fn two_projects_get_keys_and_secrets_of_their_own() {
		let Some(postgres) = Postgres::start() else { return };
		let projects = Projects::connect(&postgres.address).await.unwrap();
		let (one, two) = (
			projects.create("one", None).await.unwrap(),
			projects.create("two", None).await.unwrap(),
		);

		assert!(one.id != two.id && one.key != two.key && one.secret != two.secret);
		assert!(one.key.starts_with("atlas_") && one.key.len() == 6 + 2 * SECRET_BYTES);
	}
}
