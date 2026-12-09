use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

const REMEMBERED_FOR: Duration = Duration::from_secs(60);
const CONNECTIONS: u32 = 5;
const ID_BYTES: usize = 8;
const SECRET_BYTES: usize = 32;

const TABLES: [&str; 3] = [
	"CREATE TABLE IF NOT EXISTS projects (
		id text PRIMARY KEY,
		name text NOT NULL,
		key_hash text NOT NULL UNIQUE,
		secret text NOT NULL,
		account text,
		created timestamptz NOT NULL DEFAULT now()
	)",
	"ALTER TABLE projects ADD COLUMN IF NOT EXISTS account text",
	"CREATE INDEX IF NOT EXISTS projects_account ON projects (account)",
];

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

#[derive(Serialize)]
pub struct Listed {
	pub id: String,
	pub name: String,
	pub created: String,
}

struct Remembered {
	project: Arc<Project>,
	at: Instant,
}

impl Projects {
	pub async fn connect(address: &str) -> Result<Projects, sqlx::Error> {
		let database = PgPoolOptions::new().max_connections(CONNECTIONS).connect(address).await?;

		for table in TABLES {
			sqlx::query(table).execute(&database).await?;
		}

		Ok(Projects { database: Some(database), remembered: Mutex::new(HashMap::new()) })
	}

	pub fn database(&self) -> Result<&PgPool, sqlx::Error> {
		self.database.as_ref().ok_or(sqlx::Error::PoolClosed)
	}

	pub async fn create(&self, name: &str, account: Option<&str>) -> Result<Created, sqlx::Error> {
		let (id, key) =
			(format!("prj_{}", random(ID_BYTES)), format!("atlas_{}", random(SECRET_BYTES)));
		let secret = random(SECRET_BYTES);
		let insert = "INSERT INTO projects (id, name, key_hash, secret, account) VALUES ($1, $2, $3, $4, $5)";
		let insert = sqlx::query(insert).bind(&id).bind(name).bind(hashed(&key)).bind(&secret);

		insert.bind(account).execute(self.database()?).await?;

		Ok(Created { id, key, secret })
	}

	pub async fn owned(&self, account: &str) -> Result<Vec<Listed>, sqlx::Error> {
		let find = "SELECT id, name, to_char(created AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') FROM projects WHERE account = $1 ORDER BY created";
		let rows: Vec<(String, String, String)> =
			sqlx::query_as(find).bind(account).fetch_all(self.database()?).await?;

		Ok(rows.into_iter().map(|(id, name, created)| Listed { id, name, created }).collect())
	}

	pub async fn secret(&self, id: &str, account: &str) -> Result<Option<String>, sqlx::Error> {
		let find = "SELECT secret FROM projects WHERE id = $1 AND account = $2";
		let row: Option<(String,)> =
			sqlx::query_as(find).bind(id).bind(account).fetch_optional(self.database()?).await?;

		Ok(row.map(|(secret,)| secret))
	}

	pub async fn rolled(&self, id: &str, account: &str) -> Result<Option<String>, sqlx::Error> {
		let key = format!("atlas_{}", random(SECRET_BYTES));
		let roll = "UPDATE projects SET key_hash = $1 FROM (SELECT key_hash FROM projects WHERE id = $2 AND account = $3 FOR UPDATE) old WHERE id = $2 RETURNING old.key_hash";
		let roll = sqlx::query_as(roll).bind(hashed(&key)).bind(id).bind(account);
		let row: Option<(String,)> = roll.fetch_optional(self.database()?).await?;

		Ok(row.map(|(old,)| {
			self.forget(&format!("key_hash:{old}"));

			key
		}))
	}

	pub async fn deleted(&self, id: &str, account: &str) -> Result<bool, sqlx::Error> {
		let delete = "DELETE FROM projects WHERE id = $1 AND account = $2 RETURNING key_hash";
		let row: Option<(String,)> =
			sqlx::query_as(delete).bind(id).bind(account).fetch_optional(self.database()?).await?;

		if let Some((key,)) = &row {
			self.forget(&format!("key_hash:{key}"));
			self.forget(&format!("id:{id}"));
		}

		Ok(row.is_some())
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

	fn forget(&self, name: &str) {
		self.remembered.lock().expect("no holder panics").remove(name);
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

	#[tokio::test]
	async fn a_project_is_only_managed_by_its_account() {
		let Some(postgres) = Postgres::start() else { return };
		let projects = Projects::connect(&postgres.address).await.unwrap();
		let created = projects.create("acme", Some("acc_one")).await.unwrap();

		assert_eq!(projects.owned("acc_one").await.unwrap()[0].name, "acme");
		assert!(projects.owned("acc_two").await.unwrap().is_empty());
		assert!(projects.secret(&created.id, "acc_two").await.unwrap().is_none());
		assert!(projects.rolled(&created.id, "acc_two").await.unwrap().is_none());
		assert!(!projects.deleted(&created.id, "acc_two").await.unwrap());
		assert_eq!(projects.secret(&created.id, "acc_one").await.unwrap().unwrap(), created.secret);

		projects.keyed(&created.key).await.unwrap().unwrap();
		let key = projects.rolled(&created.id, "acc_one").await.unwrap().unwrap();

		assert!(projects.keyed(&created.key).await.unwrap().is_none());
		assert_eq!(projects.keyed(&key).await.unwrap().unwrap().id, created.id);
		assert!(projects.deleted(&created.id, "acc_one").await.unwrap());
		assert!(projects.keyed(&key).await.unwrap().is_none());
		assert!(projects.named(&created.id).await.unwrap().is_none());
	}
}
