use std::sync::OnceLock;

use argon2::Argon2;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use sqlx::PgPool;

use crate::projects::{hashed, random};

const SESSION_BYTES: usize = 32;
const ID_BYTES: usize = 8;
const SALT_BYTES: usize = 16;

const TABLES: [&str; 3] = [
	"CREATE TABLE IF NOT EXISTS accounts (
		id text PRIMARY KEY,
		email text NOT NULL UNIQUE,
		password text NOT NULL,
		created timestamptz NOT NULL DEFAULT now()
	)",
	"CREATE TABLE IF NOT EXISTS sessions (
		token_hash text PRIMARY KEY,
		account text NOT NULL REFERENCES accounts (id) ON DELETE CASCADE,
		expires timestamptz NOT NULL
	)",
	"DELETE FROM sessions WHERE expires < now()",
];

static UNKNOWN: OnceLock<String> = OnceLock::new();

pub struct Accounts {
	database: PgPool,
}

#[derive(Clone, Debug)]
pub struct Account {
	pub id: String,
	pub email: String,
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
		let (id, password) = (format!("acc_{}", random(ID_BYTES)), password.to_string());
		let password = tokio::task::spawn_blocking(move || protected(&password)).await;
		let password = password.map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
		let insert = "INSERT INTO accounts (id, email, password) VALUES ($1, $2, $3) ON CONFLICT (email) DO NOTHING";
		let inserted = sqlx::query(insert)
			.bind(&id)
			.bind(email)
			.bind(password)
			.execute(&self.database)
			.await?;

		Ok((inserted.rows_affected() > 0).then(|| Account { id, email: email.to_string() }))
	}

	pub async fn checked(
		&self,
		email: &str,
		password: &str,
	) -> Result<Option<Account>, sqlx::Error> {
		let row: Option<(String, String)> =
			sqlx::query_as("SELECT id, password FROM accounts WHERE email = $1")
				.bind(email)
				.fetch_optional(&self.database)
				.await?;
		let (id, stored) = row.unzip();
		let (stored, password) = (stored.unwrap_or_else(unknown), password.to_string());
		let matches = tokio::task::spawn_blocking(move || matches(&stored, &password)).await;

		Ok(id
			.filter(|_| matches.unwrap_or(false))
			.map(|id| Account { id, email: email.to_string() }))
	}

	pub async fn start(&self, account: &str) -> Result<String, sqlx::Error> {
		let token = random(SESSION_BYTES);
		let insert = "INSERT INTO sessions (token_hash, account, expires) VALUES ($1, $2, now() + interval '30 days')";

		sqlx::query(insert).bind(hashed(&token)).bind(account).execute(&self.database).await?;

		Ok(token)
	}

	pub async fn signed_in(&self, token: &str) -> Result<Option<Account>, sqlx::Error> {
		let find = "SELECT accounts.id, accounts.email FROM sessions JOIN accounts ON accounts.id = sessions.account WHERE token_hash = $1 AND expires > now()";
		let row: Option<(String, String)> =
			sqlx::query_as(find).bind(hashed(token)).fetch_optional(&self.database).await?;

		Ok(row.map(|(id, email)| Account { id, email }))
	}

	pub async fn end(&self, token: &str) -> Result<(), sqlx::Error> {
		let delete = "DELETE FROM sessions WHERE token_hash = $1";

		sqlx::query(delete).bind(hashed(token)).execute(&self.database).await.map(|_| ())
	}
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
