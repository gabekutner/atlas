use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::accounts::Accounts;
use crate::projects::{Listed, Projects};
use crate::refusal::Refusal;
use crate::signing::signed_in;

const BODY_LIMIT: usize = 4 << 10;
const LONGEST_NAME: usize = 64;

pub struct Managing {
	accounts: Arc<Accounts>,
	projects: Arc<Projects>,
}

#[derive(Deserialize)]
struct Naming {
	name: String,
}

impl Managing {
	pub fn new(accounts: Arc<Accounts>, projects: Arc<Projects>) -> Managing {
		Managing { accounts, projects }
	}

	pub fn router(self) -> Router {
		Router::new()
			.route("/projects", get(list).post(create))
			.route("/projects/{id}", delete(remove))
			.route("/projects/{id}/key", post(roll))
			.route("/projects/{id}/secret", get(reveal))
			.layer(DefaultBodyLimit::max(BODY_LIMIT))
			.with_state(Arc::new(self))
	}
}

async fn list(
	State(managing): State<Arc<Managing>>,
	headers: HeaderMap,
) -> Result<Json<Vec<Listed>>, Refusal> {
	let account = signed_in(&managing.accounts, &headers).await?;

	Ok(Json(managing.projects.owned(&account.id).await?))
}

async fn create(
	State(managing): State<Arc<Managing>>,
	headers: HeaderMap,
	body: Result<Json<Naming>, JsonRejection>,
) -> Result<Response, Refusal> {
	let account = signed_in(&managing.accounts, &headers).await?;

	let Ok(Json(naming)) = body else {
		return Err(Refusal::invalid("invalid_body", "The request body needs a name."));
	};

	let name = naming.name.trim();

	if name.is_empty() || name.chars().count() > LONGEST_NAME {
		let message =
			format!("A project name needs to be between 1 and {LONGEST_NAME} characters.");

		return Err(Refusal::invalid("invalid_name", message));
	}

	let created = managing.projects.create(name, Some(&account.id)).await?;
	let created = json!({"id": created.id, "name": name, "key": created.key});

	Ok((StatusCode::CREATED, Json(created)).into_response())
}

async fn remove(
	State(managing): State<Arc<Managing>>,
	Path(id): Path<String>,
	headers: HeaderMap,
) -> Result<StatusCode, Refusal> {
	let account = signed_in(&managing.accounts, &headers).await?;

	if !managing.projects.deleted(&id, &account.id).await? {
		return Err(unknown());
	}

	Ok(StatusCode::NO_CONTENT)
}

async fn roll(
	State(managing): State<Arc<Managing>>,
	Path(id): Path<String>,
	headers: HeaderMap,
) -> Result<Json<Value>, Refusal> {
	let account = signed_in(&managing.accounts, &headers).await?;
	let key = managing.projects.rolled(&id, &account.id).await?.ok_or_else(unknown)?;

	Ok(Json(json!({"key": key})))
}

async fn reveal(
	State(managing): State<Arc<Managing>>,
	Path(id): Path<String>,
	headers: HeaderMap,
) -> Result<Json<Value>, Refusal> {
	let account = signed_in(&managing.accounts, &headers).await?;
	let secret = managing.projects.secret(&id, &account.id).await?.ok_or_else(unknown)?;

	Ok(Json(json!({"secret": secret})))
}

fn unknown() -> Refusal {
	Refusal::new(StatusCode::NOT_FOUND, "project_not_found", "There is no project with this ID.")
}

#[cfg(test)]
mod tests {
	use axum::body::{Body, to_bytes};
	use axum::http::{Method, Request};
	use tower::ServiceExt;

	use super::*;
	use crate::testing::Postgres;

	async fn sent(
		router: &Router,
		method: Method,
		path: &str,
		body: &str,
		cookie: &str,
	) -> Response {
		let request = Request::builder()
			.method(method)
			.uri(path)
			.header("content-type", "application/json")
			.header("cookie", cookie)
			.body(Body::from(body.to_string()))
			.unwrap();

		router.clone().oneshot(request).await.unwrap()
	}

	async fn read(response: Response) -> Value {
		let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();

		serde_json::from_slice(&body).unwrap()
	}

	async fn signed_up(accounts: &Accounts, email: &str) -> String {
		let account = accounts.create(email, "correct horse").await.unwrap().unwrap();

		format!("atlas_session={}", accounts.start(&account.id).await.unwrap())
	}

	#[tokio::test]
	async fn an_account_manages_only_its_own_projects() {
		let Some(postgres) = Postgres::start() else { return };
		let projects = Arc::new(Projects::connect(&postgres.address).await.unwrap());
		let accounts = Accounts::new(projects.database().unwrap().clone()).await.unwrap();
		let accounts = Arc::new(accounts);
		let (owner, other) = (
			signed_up(&accounts, "a@example.com").await,
			signed_up(&accounts, "b@example.com").await,
		);
		let router = Managing::new(accounts, Arc::clone(&projects)).router();

		let created =
			sent(&router, Method::POST, "/projects", r#"{"name":" Production "}"#, &owner);
		let created = read(created.await).await;
		let (id, key) = (created["id"].as_str().unwrap(), created["key"].as_str().unwrap());
		let path = format!("/projects/{id}");
		let listed = read(sent(&router, Method::GET, "/projects", "", &owner).await).await;
		let hidden = read(sent(&router, Method::GET, "/projects", "", &other).await).await;
		let secret = sent(&router, Method::GET, &format!("{path}/secret"), "", &owner).await;
		let rolled = sent(&router, Method::POST, &format!("{path}/key"), "", &owner).await;
		let rolled = read(rolled).await;

		assert_eq!(listed[0]["name"], "Production");
		assert_eq!(hidden.as_array().unwrap().len(), 0);
		assert_eq!(read(secret).await["secret"].as_str().unwrap().len(), 64);
		assert!(rolled["key"].as_str().unwrap() != key);
		assert!(projects.keyed(key).await.unwrap().is_none());
		assert_eq!(sent(&router, Method::GET, "/projects", "", "").await.status(), 401);
		assert_eq!(
			sent(&router, Method::POST, "/projects", r#"{"name":" "}"#, &owner).await.status(),
			400
		);
		assert_eq!(sent(&router, Method::DELETE, &path, "", &other).await.status(), 404);
		assert_eq!(sent(&router, Method::DELETE, &path, "", &owner).await.status(), 204);
		assert_eq!(sent(&router, Method::DELETE, &path, "", &owner).await.status(), 404);
	}
}
