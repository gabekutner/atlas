use std::sync::OnceLock;

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use sqlx::PgPool;

use crate::projects::{hashed, random};

const SESSION_BYTES: usize = 32;
const ID_BYTES: usize = 8;
const SALT_BYTES: usize = 16;

const TABLES: [&str; 9] = [
	"CREATE TABLE IF NOT EXISTS accounts (
		id text PRIMARY KEY,
		email text NOT NULL UNIQUE,
		password text,
		github text UNIQUE,
		google text UNIQUE,
		verified boolean NOT NULL DEFAULT false,
		created timestamptz NOT NULL DEFAULT now()
	)",
	"ALTER TABLE accounts ALTER COLUMN password DROP NOT NULL",
	"ALTER TABLE accounts ADD COLUMN IF NOT EXISTS github text UNIQUE",
	"ALTER TABLE accounts ADD COLUMN IF NOT EXISTS google text UNIQUE",
	"ALTER TABLE accounts ADD COLUMN IF NOT EXISTS verified boolean NOT NULL DEFAULT false",
	"CREATE TABLE IF NOT EXISTS sessions (
		token_hash text PRIMARY KEY,
		account text NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
		expires timestamptz NOT NULL
	)",
	"CREATE TABLE IF NOT EXISTS links (
		token_hash text PRIMARY KEY,
		account text NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
		purpose text NOT NULL,
		expires timestamptz NOT NULL
	)",
	"DELETE FROM sessions WHERE expires < now()",
	"DELETE FROM links WHERE expires < now()",
];

pub const VERIFY: &str = "verify";
pub const RESET: &str = "reset";

static UNKNOWN: OnceLock<String> = OnceLock::new();

pub struct Accounts {
	database: PgPool,
}

#[derive(Clone, Debug)]
pub struct Account {
	pub id: String,
	pub email: String,
	pub verified: bool,
}

impl Accounts {
	pub async fn new(database: PgPool) -> Result<Accounts, sqlx::Error> {
		for table in TABLES {
			sqlx::query(table).execute(&database).await?;
		}

		Ok(Accounts { database })
	}

	pub async fn create(
		&self,
		email: &str,
		password: &str,
	) -> Result<Option<Account>, sqlx::Error> {
		let (id, password) = (format!("acc_{}", random(ID_BYTES)), secured(password).await?);
		let insert = "INSERT INTO accounts (id, email, password) VALUES ($1, $2, $3) ON CONFLICT (email) DO UPDATE SET password = EXCLUDED.password WHERE NOT accounts.verified RETURNING id, email, verified";
		let insert = sqlx::query_as(insert).bind(id).bind(email).bind(password);
		let row: Option<(String, String, bool)> = insert.fetch_optional(&self.database).await?;

		Ok(row.map(account))
	}

	pub async fn checked(
		&self,
		email: &str,
		password: &str,
	) -> Result<Option<Account>, sqlx::Error> {
		let find = "SELECT id, email, verified, password FROM accounts WHERE email = $1";
		let row: Option<(String, String, bool, Option<String>)> =
			sqlx::query_as(find).bind(email).fetch_optional(&self.database).await?;
		let stored = row.as_ref().and_then(|row| row.3.clone()).unwrap_or_else(unknown);
		let password = password.to_string();
		let matches = tokio::task::spawn_blocking(move || matches(&stored, &password)).await;

		Ok(row.filter(|_| matches.unwrap_or(false)).map(|(id, email, verified, _)| Account {
			id,
			email,
			verified,
		}))
	}

	pub async fn found(&self, email: &str) -> Result<Option<Account>, sqlx::Error> {
		let find = "SELECT id, email, verified FROM accounts WHERE email = $1";
		let row: Option<(String, String, bool)> =
			sqlx::query_as(find).bind(email).fetch_optional(&self.database).await?;

		Ok(row.map(account))
	}

	pub async fn link(
		&self,
		account: &str,
		purpose: &'static str,
		hours: i32,
	) -> Result<String, sqlx::Error> {
		let token = random(SESSION_BYTES);
		let insert = "INSERT INTO links (token_hash, account, purpose, expires) VALUES ($1, $2, $3, now() + make_interval(hours => $4))";
		let insert = sqlx::query(insert).bind(hashed(&token)).bind(account).bind(purpose);

		insert.bind(hours).execute(&self.database).await?;

		Ok(token)
	}

	pub async fn verified(&self, token: &str) -> Result<Option<Account>, sqlx::Error> {
		let verify = "WITH used AS (DELETE FROM links WHERE token_hash = $1 AND purpose = 'verify' AND expires > now() RETURNING account) UPDATE accounts SET verified = true FROM used WHERE accounts.id = used.account RETURNING accounts.id, accounts.email, accounts.verified";
		let row: Option<(String, String, bool)> =
			sqlx::query_as(verify).bind(hashed(token)).fetch_optional(&self.database).await?;

		Ok(row.map(account))
	}

	pub async fn reset(&self, token: &str, password: &str) -> Result<Option<Account>, sqlx::Error> {
		let reset = "WITH used AS (DELETE FROM links WHERE token_hash = $1 AND purpose = 'reset' AND expires > now() RETURNING account) UPDATE accounts SET password = $2, verified = true FROM used WHERE accounts.id = used.account RETURNING accounts.id, accounts.email, accounts.verified";
		let reset = sqlx::query_as(reset).bind(hashed(token)).bind(secured(password).await?);
		let row: Option<(String, String, bool)> = reset.fetch_optional(&self.database).await?;

		if let Some((id, _, _)) = &row {
			let end = "DELETE FROM sessions WHERE account = $1";

			sqlx::query(end).bind(id).execute(&self.database).await?;
		}

		Ok(row.map(account))
	}

	pub async fn identified(
		&self,
		provider: &'static str,
		id: &str,
		email: &str,
	) -> Result<Account, sqlx::Error> {
		let find = format!("SELECT id, email, verified FROM accounts WHERE {provider} = $1");
		let link = format!(
			"UPDATE accounts SET {provider} = $1, password = CASE WHEN verified THEN password END, verified = true WHERE email = $2 RETURNING id, email, verified"
		);
		let insert = format!(
			"INSERT INTO accounts (id, email, {provider}, verified) VALUES ($3, $2, $1, true) RETURNING id, email, verified"
		);
		let created = format!("acc_{}", random(ID_BYTES));
		let mut row: Option<(String, String, bool)> =
			sqlx::query_as(&find).bind(id).fetch_optional(&self.database).await?;

		if row.is_none() {
			row = sqlx::query_as(&link).bind(id).bind(email).fetch_optional(&self.database).await?;
		}

		let row = match row {
			Some(row) => row,
			None => {
				let insert = sqlx::query_as(&insert).bind(id).bind(email).bind(created);

				insert.fetch_one(&self.database).await?
			}
		};

		Ok(account(row))
	}

	pub async fn start(&self, account: &str) -> Result<String, sqlx::Error> {
		let token = random(SESSION_BYTES);
		let insert = "INSERT INTO sessions (token_hash, account, expires) VALUES ($1, $2, now() + interval '30 days')";

		sqlx::query(insert).bind(hashed(&token)).bind(account).execute(&self.database).await?;

		Ok(token)
	}

	pub async fn signed_in(&self, token: &str) -> Result<Option<Account>, sqlx::Error> {
		let find = "SELECT accounts.id, accounts.email, accounts.verified FROM sessions JOIN accounts ON accounts.id = sessions.account WHERE token_hash = $1 AND expires > now()";
		let row: Option<(String, String, bool)> =
			sqlx::query_as(find).bind(hashed(token)).fetch_optional(&self.database).await?;

		Ok(row.map(account))
	}

	pub async fn end(&self, token: &str) -> Result<(), sqlx::Error> {
		let delete = "DELETE FROM sessions WHERE token_hash = $1";

		sqlx::query(delete).bind(hashed(token)).execute(&self.database).await.map(|_| ())
	}
}

fn account((id, email, verified): (String, String, bool)) -> Account {
	Account { id, email, verified }
}

async fn secured(password: &str) -> Result<String, sqlx::Error> {
	let password = password.to_string();
	let secured = tokio::task::spawn_blocking(move || protected(&password)).await;

	secured.map_err(|error| sqlx::Error::Protocol(error.to_string()))
}

fn protected(password: &str) -> String {
	let mut salt = [0; SALT_BYTES];
	getrandom::fill(&mut salt).expect("the system can give random bytes");
	let salt = SaltString::encode_b64(&salt).expect("a salt of this size can be encoded");
	let protected = Argon2::default().hash_password(password.as_bytes(), &salt);

	protected.expect("a password can always be hashed").to_string()
}

fn matches(stored: &str, password: &str) -> bool {
	let Ok(stored) = PasswordHash::new(stored) else {
		return false;
	};

	Argon2::default().verify_password(password.as_bytes(), &stored).is_ok()
}

fn unknown() -> String {
	UNKNOWN.get_or_init(|| protected(&random(SESSION_BYTES))).clone()
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::projects::Projects;
	use crate::testing::Postgres;

	async fn accounts(postgres: &Postgres) -> Accounts {
		let projects = Projects::connect(&postgres.address).await.unwrap();

		Accounts::new(projects.database().unwrap().clone()).await.unwrap()
	}

	#[tokio::test]
	async fn an_account_is_checked_by_its_email_and_password() {
		let Some(postgres) = Postgres::start() else { return };
		let accounts = accounts(&postgres).await;
		let created = accounts.create("a@example.com", "correct horse").await.unwrap().unwrap();

		let checked = accounts.checked("a@example.com", "correct horse").await.unwrap().unwrap();

		assert_eq!(checked.id, created.id);
		assert!(accounts.checked("a@example.com", "wrong").await.unwrap().is_none());
		assert!(accounts.checked("b@example.com", "correct horse").await.unwrap().is_none());
	}

	#[tokio::test]
	async fn an_email_address_only_gets_one_account() {
		let Some(postgres) = Postgres::start() else { return };
		let accounts = accounts(&postgres).await;

		let created = accounts.create("a@example.com", "first password").await.unwrap().unwrap();
		let again = accounts.create("a@example.com", "second password").await.unwrap().unwrap();
		let token = accounts.link(&created.id, VERIFY, 1).await.unwrap();

		assert_eq!(again.id, created.id);
		assert!(accounts.checked("a@example.com", "second password").await.unwrap().is_some());
		assert!(accounts.verified(&token).await.unwrap().unwrap().verified);
		assert!(accounts.create("a@example.com", "third password").await.unwrap().is_none());
	}

	#[tokio::test]
	async fn a_link_works_once_and_only_for_its_purpose() {
		let Some(postgres) = Postgres::start() else { return };
		let accounts = accounts(&postgres).await;
		let created = accounts.create("a@example.com", "first password").await.unwrap().unwrap();
		let session = accounts.start(&created.id).await.unwrap();
		let verify = accounts.link(&created.id, VERIFY, 1).await.unwrap();
		let reset = accounts.link(&created.id, RESET, 1).await.unwrap();
		let expired = accounts.link(&created.id, RESET, -1).await.unwrap();

		assert!(accounts.reset(&verify, "second password").await.unwrap().is_none());
		assert!(accounts.reset(&expired, "second password").await.unwrap().is_none());
		assert!(accounts.reset(&reset, "second password").await.unwrap().is_some());
		assert!(accounts.reset(&reset, "third password").await.unwrap().is_none());
		assert!(accounts.checked("a@example.com", "second password").await.unwrap().is_some());
		assert!(accounts.signed_in(&session).await.unwrap().is_none());
	}

	#[tokio::test]
	async fn a_provider_identity_keeps_one_account() {
		let Some(postgres) = Postgres::start() else { return };
		let accounts = accounts(&postgres).await;
		let created = accounts.create("a@example.com", "correct horse").await.unwrap().unwrap();

		let linked = accounts.identified("github", "42", "a@example.com").await.unwrap();
		let again = accounts.identified("github", "42", "changed@example.com").await.unwrap();
		let other = accounts.identified("github", "43", "b@example.com").await.unwrap();

		assert_eq!(linked.id, created.id);
		assert_eq!(again.id, created.id);
		assert!(other.id != created.id);
		assert!(accounts.checked("a@example.com", "correct horse").await.unwrap().is_none());
	}

	#[tokio::test]
	async fn a_session_lasts_until_it_is_ended() {
		let Some(postgres) = Postgres::start() else { return };
		let accounts = accounts(&postgres).await;
		let created = accounts.create("a@example.com", "correct horse").await.unwrap().unwrap();
		let token = accounts.start(&created.id).await.unwrap();

		assert_eq!(accounts.signed_in(&token).await.unwrap().unwrap().email, "a@example.com");
		assert!(accounts.signed_in("not a token").await.unwrap().is_none());

		accounts.end(&token).await.unwrap();

		assert!(accounts.signed_in(&token).await.unwrap().is_none());
	}
}
