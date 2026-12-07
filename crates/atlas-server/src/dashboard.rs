use std::sync::Arc;

use axum::extract::rejection::{JsonRejection, PathRejection};
use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{AppendHeaders, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use redis::AsyncCommands;
use redis::aio::MultiplexedConnection;
use serde::{Deserialize, Serialize};

use crate::accounts::{Account, Accounts};
use crate::devices::usage_key;
use crate::projects::{Owned, Projects};
use crate::refusal::Refusal;

const COOKIE_NAME: &str = "atlas_session";
const BODY_LIMIT: usize = 4 << 10;
const SHORTEST_PASSWORD: usize = 8;
const LONGEST_PASSWORD: usize = 200;
const LONGEST_EMAIL: usize = 254;
const LONGEST_NAME: usize = 64;
const MOST_PROJECTS: usize = 50;

type Id = Result<Path<String>, PathRejection>;
type Body<T> = Result<Json<T>, JsonRejection>;

pub struct Dashboard {
	accounts: Accounts,
	projects: Arc<Projects>,
	redis: MultiplexedConnection,
}

#[derive(Deserialize)]
struct Entering {
	email: String,
	password: String,
}

#[derive(Deserialize)]
struct Naming {
	name: String,
}

#[derive(Serialize)]
struct Entered {
	id: String,
	email: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
	id: String,
	name: String,
	created: String,
	api_key_created: String,
	secret_key: String,
	secret_key_created: String,
	locations: u64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Credentials {
	#[serde(rename = "projectID", skip_serializing_if = "Option::is_none")]
	project_id: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	api_key: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	secret_key: Option<String>,
}

impl Dashboard {
	pub fn new(
		accounts: Accounts,
		projects: Arc<Projects>,
		redis: MultiplexedConnection,
	) -> Dashboard {
		Dashboard { accounts, projects, redis }
	}

	pub fn router(self) -> Router {
		let dashboard = Arc::new(self);
		let signed_in = Router::new()
			.route("/account", get(account))
			.route("/projects", get(list).post(create))
			.route("/projects/{id}", get(show).patch(rename).delete(delete))
			.route("/projects/{id}/api-key", post(rekey))
			.route("/projects/{id}/secret-key", post(resecret))
			.layer(from_fn_with_state(Arc::clone(&dashboard), signed_in));

		Router::new()
			.route("/accounts", post(sign_up))
			.route("/sessions", post(sign_in).delete(sign_out))
			.merge(signed_in)
			.layer(DefaultBodyLimit::max(BODY_LIMIT))
			.with_state(dashboard)
	}

	async fn entered(&self, account: Account) -> Result<Response, Refusal> {
		let token = self.accounts.start(&account.id).await?;
		let cookie = format!(
			"{COOKIE_NAME}={token}; Path=/; Max-Age=2592000; HttpOnly; Secure; SameSite=Lax"
		);
		let entered = Entered { id: account.id, email: account.email };

		Ok((AppendHeaders([(SET_COOKIE, cookie)]), Json(entered)).into_response())
	}

	async fn shown(&self, owned: Owned) -> Result<Shown, Refusal> {
		let locations: Option<u64> =
			self.redis.clone().get(usage_key(&owned.id)).await.map_err(Refusal::internal)?;
		let (locations, secret_key) = (locations.unwrap_or(0), owned.secret);
		let (created, api_key_created, secret_key_created) =
			(owned.created, owned.key_created, owned.secret_created);

		Ok(Shown {
			id: owned.id,
			name: owned.name,
			created,
			api_key_created,
			secret_key,
			secret_key_created,
			locations,
		})
	}
}

async fn signed_in(
	State(dashboard): State<Arc<Dashboard>>,
	mut request: Request,
	next: Next,
) -> Result<Response, Refusal> {
	let Some(token) = session(request.headers()) else {
		return Err(not_signed_in());
	};

	let Some(account) = dashboard.accounts.signed_in(token).await? else {
		return Err(not_signed_in());
	};

	request.extensions_mut().insert(account);

	Ok(next.run(request).await)
}

async fn sign_up(
	State(dashboard): State<Arc<Dashboard>>,
	body: Body<Entering>,
) -> Result<Response, Refusal> {
	let (email, password) = entering(body)?;

	if !email.contains('@') || email.len() > LONGEST_EMAIL {
		return Err(Refusal::invalid("invalid_email", "The email address isn't valid."));
	}

	if !(SHORTEST_PASSWORD..=LONGEST_PASSWORD).contains(&password.chars().count()) {
		let message = format!(
			"A password needs to be between {SHORTEST_PASSWORD} and {LONGEST_PASSWORD} characters."
		);

		return Err(Refusal::invalid("invalid_password", message));
	}

	let Some(account) = dashboard.accounts.create(&email, &password).await? else {
		let message = "An account with this email address already exists.";

		return Err(Refusal::new(StatusCode::CONFLICT, "email_taken", message));
	};

	dashboard.entered(account).await
}

async fn sign_in(
	State(dashboard): State<Arc<Dashboard>>,
	body: Body<Entering>,
) -> Result<Response, Refusal> {
	let (email, password) = entering(body)?;

	let Some(account) = dashboard.accounts.checked(&email, &password).await? else {
		let message = "The email address or password is wrong.";

		return Err(Refusal::unauthorized("invalid_credentials", message));
	};

	dashboard.entered(account).await
}

async fn sign_out(
	State(dashboard): State<Arc<Dashboard>>,
	headers: HeaderMap,
) -> Result<Response, Refusal> {
	if let Some(token) = session(&headers) {
		dashboard.accounts.end(token).await?;
	}

	let cookie = format!("{COOKIE_NAME}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax");

	Ok((AppendHeaders([(SET_COOKIE, cookie)]), StatusCode::NO_CONTENT).into_response())
}

async fn account(Extension(account): Extension<Account>) -> Json<Entered> {
	Json(Entered { id: account.id, email: account.email })
}

async fn list(
	State(dashboard): State<Arc<Dashboard>>,
	Extension(account): Extension<Account>,
) -> Result<Json<Vec<Shown>>, Refusal> {
	let mut shown = Vec::new();

	for owned in dashboard.projects.owned(&account.id).await? {
		shown.push(dashboard.shown(owned).await?);
	}

	Ok(Json(shown))
}

async fn create(
	State(dashboard): State<Arc<Dashboard>>,
	Extension(account): Extension<Account>,
	body: Body<Naming>,
) -> Result<Json<Credentials>, Refusal> {
	let name = named(body)?;

	if dashboard.projects.owned(&account.id).await?.len() >= MOST_PROJECTS {
		let message = format!("An account can have at most {MOST_PROJECTS} projects.");

		return Err(Refusal::new(StatusCode::CONFLICT, "too_many_projects", message));
	}

	let created = dashboard.projects.create(&name, Some(&account.id)).await?;
	let (project_id, api_key, secret_key) =
		(Some(created.id), Some(created.key), Some(created.secret));

	Ok(Json(Credentials { project_id, api_key, secret_key }))
}

async fn show(
	State(dashboard): State<Arc<Dashboard>>,
	Extension(account): Extension<Account>,
	id: Id,
) -> Result<Json<Shown>, Refusal> {
	let Path(id) = id.map_err(|_| unknown())?;
	let owned = dashboard.projects.owned_one(&account.id, &id).await?.ok_or_else(unknown)?;

	Ok(Json(dashboard.shown(owned).await?))
}

async fn rename(
	State(dashboard): State<Arc<Dashboard>>,
	Extension(account): Extension<Account>,
	id: Id,
	body: Body<Naming>,
) -> Result<StatusCode, Refusal> {
	let (Path(id), name) = (id.map_err(|_| unknown())?, named(body)?);

	done(dashboard.projects.rename(&account.id, &id, &name).await?)
}

async fn delete(
	State(dashboard): State<Arc<Dashboard>>,
	Extension(account): Extension<Account>,
	id: Id,
) -> Result<StatusCode, Refusal> {
	let Path(id) = id.map_err(|_| unknown())?;

	done(dashboard.projects.delete(&account.id, &id).await?)
}

async fn rekey(
	State(dashboard): State<Arc<Dashboard>>,
	Extension(account): Extension<Account>,
	id: Id,
) -> Result<Json<Credentials>, Refusal> {
	let Path(id) = id.map_err(|_| unknown())?;
	let api_key = dashboard.projects.rekey(&account.id, &id).await?.ok_or_else(unknown)?;

	Ok(Json(Credentials { api_key: Some(api_key), ..Credentials::default() }))
}

async fn resecret(
	State(dashboard): State<Arc<Dashboard>>,
	Extension(account): Extension<Account>,
	id: Id,
) -> Result<Json<Credentials>, Refusal> {
	let Path(id) = id.map_err(|_| unknown())?;
	let secret_key = dashboard.projects.resecret(&account.id, &id).await?.ok_or_else(unknown)?;

	Ok(Json(Credentials { secret_key: Some(secret_key), ..Credentials::default() }))
}

fn session(headers: &HeaderMap) -> Option<&str> {
	let cookies = headers.get(COOKIE)?.to_str().ok()?;
	let mut named = cookies.split(';').filter_map(|cookie| cookie.trim().split_once('='));

	named.find(|(name, _)| *name == COOKIE_NAME).map(|(_, token)| token)
}

fn entering(body: Body<Entering>) -> Result<(String, String), Refusal> {
	let Json(entering) = body.map_err(|_| unreadable())?;

	Ok((entering.email.trim().to_lowercase(), entering.password))
}

fn named(body: Body<Naming>) -> Result<String, Refusal> {
	let Json(naming) = body.map_err(|_| unreadable())?;
	let name = naming.name.trim().to_string();

	if name.is_empty() || name.chars().count() > LONGEST_NAME {
		let message =
			format!("A project's name needs to be between 1 and {LONGEST_NAME} characters.");

		return Err(Refusal::invalid("invalid_name", message));
	}

	Ok(name)
}

fn done(changed: bool) -> Result<StatusCode, Refusal> {
	if changed { Ok(StatusCode::NO_CONTENT) } else { Err(unknown()) }
}

fn unreadable() -> Refusal {
	Refusal::invalid("invalid_body", "The request body can't be read.")
}

fn unknown() -> Refusal {
	Refusal::new(StatusCode::NOT_FOUND, "project_not_found", "There is no project with this ID.")
}

fn not_signed_in() -> Refusal {
	Refusal::unauthorized("not_signed_in", "Sign in to do this.")
}

#[cfg(test)]
mod tests {
	use axum::body::{Body, to_bytes};
	use serde_json::{Value, json};
	use tower::ServiceExt;

	use super::*;
	use crate::refusal::guarded;
	use crate::testing::{Postgres, Redis};

	struct Site {
		router: Router,
		projects: Arc<Projects>,
		_postgres: Postgres,
		_redis: Redis,
	}

	async fn site() -> Option<Site> {
		let (postgres, redis) = (Postgres::start()?, Redis::start()?);
		let projects = Arc::new(Projects::connect(&postgres.address).await.unwrap());
		let accounts = Accounts::new(projects.database().unwrap().clone()).await.unwrap();
		let dashboard = Dashboard::new(accounts, Arc::clone(&projects), redis.connection().await);
		let router = guarded(dashboard.router());

		Some(Site { router, projects, _postgres: postgres, _redis: redis })
	}

	async fn call(
		site: &Site,
		method: &str,
		path: &str,
		cookie: &str,
		body: Value,
	) -> (StatusCode, String, Value) {
		let request = Request::builder()
			.method(method)
			.uri(path)
			.header("cookie", cookie)
			.header("content-type", "application/json")
			.body(Body::from(body.to_string()))
			.unwrap();
		let response = site.router.clone().oneshot(request).await.unwrap();
		let set =
			response.headers().get(SET_COOKIE).map(|cookie| cookie.to_str().unwrap().to_string());
		let cookie =
			set.and_then(|set| set.split(';').next().map(str::to_string)).unwrap_or_default();
		let (status, body) =
			(response.status(), to_bytes(response.into_body(), 1 << 20).await.unwrap());

		(status, cookie, serde_json::from_slice(&body).unwrap_or(Value::Null))
	}

	async fn signed_up(site: &Site, email: &str) -> String {
		let entering = json!({"email": email, "password": "correct horse"});

		call(site, "POST", "/accounts", "", entering).await.1
	}

	#[tokio::test]
	async fn an_account_signs_up_signs_out_and_signs_back_in() {
		let Some(site) = site().await else { return };
		let cookie = signed_up(&site, "Gabe@Example.com").await;
		let account = call(&site, "GET", "/account", &cookie, Value::Null).await;
		let again = call(
			&site,
			"POST",
			"/accounts",
			"",
			json!({"email": "gabe@example.com", "password": "correct horse"}),
		)
		.await;
		let out = call(&site, "DELETE", "/sessions", &cookie, Value::Null).await;
		let after = call(&site, "GET", "/account", &cookie, Value::Null).await;
		let wrong = call(
			&site,
			"POST",
			"/sessions",
			"",
			json!({"email": "gabe@example.com", "password": "wrong horse"}),
		)
		.await;
		let back = call(
			&site,
			"POST",
			"/sessions",
			"",
			json!({"email": "gabe@example.com", "password": "correct horse"}),
		)
		.await;

		assert!(cookie.starts_with("atlas_session=") && cookie.len() > 40);
		assert_eq!(
			(account.0, account.2["email"].as_str()),
			(StatusCode::OK, Some("gabe@example.com"))
		);
		assert_eq!(
			(again.0, again.2["code"].as_str()),
			(StatusCode::CONFLICT, Some("email_taken"))
		);
		assert_eq!(out.0, StatusCode::NO_CONTENT);
		assert_eq!(
			(after.0, after.2["code"].as_str()),
			(StatusCode::UNAUTHORIZED, Some("not_signed_in"))
		);
		assert_eq!(
			(wrong.0, wrong.2["code"].as_str()),
			(StatusCode::UNAUTHORIZED, Some("invalid_credentials"))
		);
		assert_eq!(
			call(&site, "GET", "/account", &back.1, Value::Null).await.2["id"],
			account.2["id"]
		);
	}

	#[tokio::test]
	async fn a_sign_up_needs_a_real_email_and_a_long_enough_password() {
		let Some(site) = site().await else { return };
		let email = call(
			&site,
			"POST",
			"/accounts",
			"",
			json!({"email": "gabe", "password": "correct horse"}),
		)
		.await;
		let password = call(
			&site,
			"POST",
			"/accounts",
			"",
			json!({"email": "gabe@example.com", "password": "short"}),
		)
		.await;

		assert_eq!(
			(email.0, email.2["code"].as_str()),
			(StatusCode::BAD_REQUEST, Some("invalid_email"))
		);
		assert_eq!(
			(password.0, password.2["code"].as_str()),
			(StatusCode::BAD_REQUEST, Some("invalid_password"))
		);
	}

	#[tokio::test]
	async fn a_project_is_created_listed_renamed_and_deleted_by_its_account_only() {
		let Some(site) = site().await else { return };
		let (mine, theirs) =
			(signed_up(&site, "one@example.com").await, signed_up(&site, "two@example.com").await);
		let created =
			call(&site, "POST", "/projects", &mine, json!({"name": " DoublePark "})).await.2;
		let path = format!("/projects/{}", created["projectID"].as_str().unwrap());
		let key = created["apiKey"].as_str().unwrap();

		let renamed =
			call(&site, "PATCH", &path, &mine, json!({"name": "DoublePark (test)"})).await.0;
		let listed = call(&site, "GET", "/projects", &mine, Value::Null).await.2;
		let hidden = call(&site, "GET", &path, &theirs, Value::Null).await;
		let kept = call(&site, "DELETE", &path, &theirs, Value::Null).await.0;
		let signed_out = call(&site, "GET", "/projects", "", Value::Null).await.0;

		assert_eq!(
			site.projects.keyed(key).await.unwrap().unwrap().secret,
			created["secretKey"].as_str().unwrap()
		);
		assert_eq!(
			(renamed, listed[0]["name"].as_str()),
			(StatusCode::NO_CONTENT, Some("DoublePark (test)"))
		);
		assert_eq!(
			(listed[0]["locations"].as_u64(), listed.as_array().unwrap().len()),
			(Some(0), 1)
		);
		assert_eq!(
			(hidden.0, hidden.2["code"].as_str()),
			(StatusCode::NOT_FOUND, Some("project_not_found"))
		);
		assert_eq!((kept, signed_out), (StatusCode::NOT_FOUND, StatusCode::UNAUTHORIZED));
		assert_eq!(call(&site, "GET", "/projects", &theirs, Value::Null).await.2, json!([]));
		assert_eq!(
			call(&site, "DELETE", &path, &mine, Value::Null).await.0,
			StatusCode::NO_CONTENT
		);
		assert!(site.projects.keyed(key).await.unwrap().is_none());
	}

	#[tokio::test]
	async fn regenerating_a_key_or_a_secret_stops_the_old_one_at_once() {
		let Some(site) = site().await else { return };
		let cookie = signed_up(&site, "gabe@example.com").await;
		let created =
			call(&site, "POST", "/projects", &cookie, json!({"name": "DoublePark"})).await.2;
		let (id, old) =
			(created["projectID"].as_str().unwrap(), created["apiKey"].as_str().unwrap());
		assert!(site.projects.keyed(old).await.unwrap().is_some());

		let rekeyed =
			call(&site, "POST", &format!("/projects/{id}/api-key"), &cookie, Value::Null).await.2;
		let resecreted =
			call(&site, "POST", &format!("/projects/{id}/secret-key"), &cookie, Value::Null)
				.await
				.2;
		let (key, secret) =
			(rekeyed["apiKey"].as_str().unwrap(), resecreted["secretKey"].as_str().unwrap());

		assert!(key != old && secret != created["secretKey"].as_str().unwrap());
		assert!(site.projects.keyed(old).await.unwrap().is_none());
		assert_eq!(site.projects.keyed(key).await.unwrap().unwrap().secret, secret);
		assert_eq!(site.projects.named(id).await.unwrap().unwrap().secret, secret);
	}
}
