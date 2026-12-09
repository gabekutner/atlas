use std::sync::Arc;

use axum::extract::rejection::JsonRejection;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{AppendHeaders, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::accounts::{Account, Accounts, RESET, VERIFY};
use crate::mailer::Mailer;
use crate::oauth::Provider;
use crate::projects::random;
use crate::refusal::Refusal;

const COOKIE_NAME: &str = "atlas_session";
const STATE_NAME: &str = "atlas_oauth_state";
const STATE_BYTES: usize = 16;
const BODY_LIMIT: usize = 4 << 10;
const SHORTEST_PASSWORD: usize = 8;
const LONGEST_PASSWORD: usize = 200;
const LONGEST_EMAIL: usize = 254;
const VERIFY_HOURS: i32 = 24;
const RESET_HOURS: i32 = 1;
const UNVERIFIED: &str = "Verify your email address first. We sent you a new link.";
const EXPIRED: &str = "This link has expired. Request a new one.";

type Body<T> = Result<Json<T>, JsonRejection>;

pub struct Signing {
	accounts: Arc<Accounts>,
	providers: Vec<Provider>,
	mailer: Mailer,
	website: String,
}

#[derive(Deserialize)]
struct Entering {
	email: String,
	password: String,
}

#[derive(Deserialize)]
struct Forgetting {
	email: String,
}

#[derive(Deserialize)]
struct Resetting {
	password: String,
}

#[derive(Deserialize)]
struct Returning {
	code: Option<String>,
	state: Option<String>,
}

#[derive(Serialize)]
struct Entered {
	id: String,
	email: String,
}

impl Signing {
	pub fn new(
		accounts: Arc<Accounts>,
		providers: Vec<Provider>,
		mailer: Mailer,
		website: String,
	) -> Signing {
		Signing { accounts, providers, mailer, website }
	}

	pub fn router(self) -> Router {
		Router::new()
			.route("/accounts", post(sign_up))
			.route("/sessions", post(sign_in).delete(sign_out))
			.route("/account", get(account))
			.route("/verifications/{token}", get(verify))
			.route("/password-resets", post(forget))
			.route("/password-resets/{token}", post(reset))
			.route("/oauth/{provider}", get(leave))
			.route("/oauth/{provider}/callback", get(come_back))
			.layer(DefaultBodyLimit::max(BODY_LIMIT))
			.with_state(Arc::new(self))
	}

	async fn entered(&self, account: Account) -> Result<Response, Refusal> {
		let cookie = self.session(&account).await?;
		let entered = Entered { id: account.id, email: account.email };

		Ok((AppendHeaders([(SET_COOKIE, cookie)]), Json(entered)).into_response())
	}

	async fn session(&self, account: &Account) -> Result<String, sqlx::Error> {
		let token = self.accounts.start(&account.id).await?;

		Ok(format!(
			"{COOKIE_NAME}={token}; Path=/; Max-Age=2592000; HttpOnly; Secure; SameSite=Lax"
		))
	}

	async fn invite(&self, account: &Account) -> Result<(), Refusal> {
		let token = self.accounts.link(&account.id, VERIFY, VERIFY_HOURS).await?;
		let text = format!(
			"Open this link to verify your email address and finish creating your Atlas account:\n\n{}/api/verifications/{token}\n\nThe link works for {VERIFY_HOURS} hours. If you didn't create an account, ignore this email.",
			self.website
		);
		let sent = self.mailer.send(&account.email, "Verify your email address", &text).await;

		sent.map_err(Refusal::internal)
	}

	async fn remind(&self, account: &Account) -> Result<(), Refusal> {
		let token = self.accounts.link(&account.id, RESET, RESET_HOURS).await?;
		let text = format!(
			"Open this link to set a new password for your Atlas account:\n\n{}/reset-password?token={token}\n\nThe link works for {RESET_HOURS} hour. If you didn't ask for it, ignore this email.",
			self.website
		);
		let sent = self.mailer.send(&account.email, "Reset your password", &text).await;

		sent.map_err(Refusal::internal)
	}

	fn provider(&self, name: &str) -> Result<&Provider, Refusal> {
		let provider = self.providers.iter().find(|provider| provider.name == name);

		provider.ok_or_else(|| {
			Refusal::new(StatusCode::NOT_FOUND, "not_found", "There is no endpoint at this path.")
		})
	}

	fn redirect(&self, provider: &Provider) -> String {
		format!("{}/api/oauth/{}/callback", self.website, provider.name)
	}

	async fn returned(
		&self,
		provider: &Provider,
		returning: Returning,
		headers: &HeaderMap,
	) -> Result<String, String> {
		let (Some(code), Some(state)) = (returning.code, returning.state) else {
			return Err("the provider sent no code".to_string());
		};

		if cookie(headers, STATE_NAME) != Some(state.as_str()) {
			return Err("the state doesn't match the one that left".to_string());
		}

		let identity = provider.identity(&code, &self.redirect(provider)).await?;
		let account = self.accounts.identified(provider.name, &identity.id, &identity.email);
		let account = account.await.map_err(|error| error.to_string())?;

		self.session(&account).await.map_err(|error| error.to_string())
	}
}

async fn sign_up(
	State(signing): State<Arc<Signing>>,
	body: Body<Entering>,
) -> Result<Response, Refusal> {
	let (email, password) = entering(body)?;

	if !email.contains('@') || email.len() > LONGEST_EMAIL {
		return Err(Refusal::invalid("invalid_email", "The email address isn't valid."));
	}

	usable(&password)?;

	let Some(account) = signing.accounts.create(&email, &password).await? else {
		let message = "An account with this email address already exists.";

		return Err(Refusal::new(StatusCode::CONFLICT, "email_taken", message));
	};

	signing.invite(&account).await?;

	Ok(StatusCode::ACCEPTED.into_response())
}

async fn sign_in(
	State(signing): State<Arc<Signing>>,
	body: Body<Entering>,
) -> Result<Response, Refusal> {
	let (email, password) = entering(body)?;

	let Some(account) = signing.accounts.checked(&email, &password).await? else {
		let message = "The email address or password is wrong.";

		return Err(Refusal::unauthorized("invalid_credentials", message));
	};

	if !account.verified {
		signing.invite(&account).await?;

		return Err(Refusal::new(StatusCode::FORBIDDEN, "email_unverified", UNVERIFIED));
	}

	signing.entered(account).await
}

async fn sign_out(
	State(signing): State<Arc<Signing>>,
	headers: HeaderMap,
) -> Result<Response, Refusal> {
	if let Some(token) = session(&headers) {
		signing.accounts.end(token).await?;
	}

	let cookie = format!("{COOKIE_NAME}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax");

	Ok((AppendHeaders([(SET_COOKIE, cookie)]), StatusCode::NO_CONTENT).into_response())
}

async fn account(
	State(signing): State<Arc<Signing>>,
	headers: HeaderMap,
) -> Result<Json<Entered>, Refusal> {
	let account = signed_in(&signing.accounts, &headers).await?;

	Ok(Json(Entered { id: account.id, email: account.email }))
}

async fn verify(
	State(signing): State<Arc<Signing>>,
	Path(token): Path<String>,
) -> Result<Response, Refusal> {
	let Some(account) = signing.accounts.verified(&token).await? else {
		return Ok(Redirect::to(&format!("{}/sign-in?error=link", signing.website)).into_response());
	};

	let cookie = signing.session(&account).await?;
	let address = format!("{}/dashboard", signing.website);

	Ok((AppendHeaders([(SET_COOKIE, cookie)]), Redirect::to(&address)).into_response())
}

async fn forget(
	State(signing): State<Arc<Signing>>,
	body: Body<Forgetting>,
) -> Result<StatusCode, Refusal> {
	let Ok(Json(forgetting)) = body else {
		return Err(Refusal::invalid("invalid_body", "The request body needs an email."));
	};

	if let Some(account) = signing.accounts.found(&forgetting.email.trim().to_lowercase()).await? {
		signing.remind(&account).await?;
	}

	Ok(StatusCode::ACCEPTED)
}

async fn reset(
	State(signing): State<Arc<Signing>>,
	Path(token): Path<String>,
	body: Body<Resetting>,
) -> Result<Response, Refusal> {
	let Ok(Json(resetting)) = body else {
		return Err(Refusal::invalid("invalid_body", "The request body needs a password."));
	};

	usable(&resetting.password)?;

	let Some(account) = signing.accounts.reset(&token, &resetting.password).await? else {
		return Err(Refusal::invalid("invalid_link", EXPIRED));
	};

	signing.entered(account).await
}

async fn leave(
	State(signing): State<Arc<Signing>>,
	Path(name): Path<String>,
) -> Result<Response, Refusal> {
	let provider = signing.provider(&name)?;
	let state = random(STATE_BYTES);
	let cookie =
		format!("{STATE_NAME}={state}; Path=/; Max-Age=600; HttpOnly; Secure; SameSite=Lax");
	let address = provider.address(&state, &signing.redirect(provider));

	Ok((AppendHeaders([(SET_COOKIE, cookie)]), Redirect::to(&address)).into_response())
}

async fn come_back(
	State(signing): State<Arc<Signing>>,
	Path(name): Path<String>,
	Query(returning): Query<Returning>,
	headers: HeaderMap,
) -> Result<Response, Refusal> {
	let provider = signing.provider(&name)?;
	let forgotten = format!("{STATE_NAME}=; Path=/; Max-Age=0; HttpOnly; Secure; SameSite=Lax");

	match signing.returned(provider, returning, &headers).await {
		Ok(session) => {
			let cookies = AppendHeaders([(SET_COOKIE, session), (SET_COOKIE, forgotten)]);

			Ok((cookies, Redirect::to(&format!("{}/dashboard", signing.website))).into_response())
		}
		Err(error) => {
			eprintln!("signing in with {name} failed: {error}");
			let address = format!("{}/sign-in?error={name}", signing.website);

			Ok((AppendHeaders([(SET_COOKIE, forgotten)]), Redirect::to(&address)).into_response())
		}
	}
}

fn entering(body: Body<Entering>) -> Result<(String, String), Refusal> {
	let Ok(Json(entering)) = body else {
		let message = "The request body needs an email and a password.";

		return Err(Refusal::invalid("invalid_body", message));
	};

	Ok((entering.email.trim().to_lowercase(), entering.password))
}

fn usable(password: &str) -> Result<(), Refusal> {
	if (SHORTEST_PASSWORD..=LONGEST_PASSWORD).contains(&password.chars().count()) {
		return Ok(());
	}

	let message = format!(
		"A password needs to be between {SHORTEST_PASSWORD} and {LONGEST_PASSWORD} characters."
	);

	Err(Refusal::invalid("invalid_password", message))
}

pub async fn signed_in(accounts: &Accounts, headers: &HeaderMap) -> Result<Account, Refusal> {
	let Some(token) = session(headers) else {
		return Err(not_signed_in());
	};

	accounts.signed_in(token).await?.ok_or_else(not_signed_in)
}

fn session(headers: &HeaderMap) -> Option<&str> {
	cookie(headers, COOKIE_NAME)
}

fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
	let cookies = headers.get(COOKIE)?.to_str().ok()?;
	let prefix = format!("{name}=");

	cookies.split(';').find_map(|cookie| cookie.trim().strip_prefix(prefix.as_str()))
}

fn not_signed_in() -> Refusal {
	Refusal::unauthorized("not_signed_in", "Sign in to do this.")
}

#[cfg(test)]
mod tests {
	use std::sync::Mutex;

	use axum::body::{Body, to_bytes};
	use axum::http::{Method, Request};
	use tower::ServiceExt;

	use super::*;
	use crate::projects::Projects;
	use crate::testing::Postgres;

	type Sent = Arc<Mutex<Vec<String>>>;

	async fn served(routes: Router) -> String {
		let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
		let address = format!("http://{}", listener.local_addr().unwrap());

		tokio::spawn(async move { axum::serve(listener, routes).await });

		address
	}

	async fn mailed(State(emails): State<Sent>, Json(email): Json<serde_json::Value>) {
		emails.lock().unwrap().push(email["text"].as_str().unwrap().to_string());
	}

	async fn started(postgres: &Postgres, providers: Vec<Provider>) -> (Router, Sent) {
		let projects = Projects::connect(&postgres.address).await.unwrap();
		let accounts = Accounts::new(projects.database().unwrap().clone()).await.unwrap();
		let emails = Sent::default();
		let inbox = Router::new().route("/emails", post(mailed)).with_state(Arc::clone(&emails));
		let mailer = Mailer::fake(&served(inbox).await);
        let accounts = Arc::new(accounts);
		let signing = Signing::new(accounts, providers, mailer, "http://website".to_string());

		(signing.router(), emails)
	}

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

	fn cookie(response: &Response) -> String {
		let cookie = response.headers().get(SET_COOKIE).unwrap().to_str().unwrap();

		cookie.split(';').next().unwrap().to_string()
	}

	fn location(response: &Response) -> String {
		response.headers().get("location").unwrap().to_str().unwrap().to_string()
	}

	async fn code(response: Response) -> String {
		let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
		let body: serde_json::Value = serde_json::from_slice(&body).unwrap();

		body["code"].as_str().unwrap().to_string()
	}

	fn linked(emails: &Sent) -> String {
		let emails = emails.lock().unwrap();
		let link = emails.last().unwrap().split_whitespace().find(|word| word.starts_with("http"));

		link.unwrap().replace("http://website/api", "").replace("http://website", "")
	}

	async fn signed_up(router: &Router, emails: &Sent, body: &str) -> String {
		sent(router, Method::POST, "/accounts", body, "").await;

		cookie(&sent(router, Method::GET, &linked(emails), "", "").await)
	}

	#[tokio::test]
	async fn signing_up_needs_the_emailed_link_before_signing_in() {
		let Some(postgres) = Postgres::start() else { return };
		let (router, emails) = started(&postgres, Vec::new()).await;
		let body = r#"{"email":" A@Example.com ","password":"correct horse"}"#;

		let signed_up = sent(&router, Method::POST, "/accounts", body, "").await;
		let early = sent(&router, Method::POST, "/sessions", body, "").await;
		let verified = sent(&router, Method::GET, &linked(&emails), "", "").await;
		let again = sent(&router, Method::GET, &linked(&emails), "", "").await;
		let cookie = cookie(&verified);

		assert_eq!(signed_up.status(), StatusCode::ACCEPTED);
		assert!(signed_up.headers().get(SET_COOKIE).is_none());
		assert_eq!(code(early).await, "email_unverified");
		assert_eq!(location(&verified), "http://website/dashboard");
		assert_eq!(location(&again), "http://website/sign-in?error=link");
		assert_eq!(
			sent(&router, Method::GET, "/account", "", &cookie).await.status(),
			StatusCode::OK
		);
		assert_eq!(
			sent(&router, Method::POST, "/sessions", body, "").await.status(),
			StatusCode::OK
		);

		let signed_out = sent(&router, Method::DELETE, "/sessions", "", &cookie).await;
		let after = sent(&router, Method::GET, "/account", "", &cookie).await;

		assert_eq!(signed_out.status(), StatusCode::NO_CONTENT);
		assert_eq!(code(after).await, "not_signed_in");
	}

	#[tokio::test]
	async fn an_emailed_link_sets_a_new_password() {
		let Some(postgres) = Postgres::start() else { return };
		let (router, emails) = started(&postgres, Vec::new()).await;
		let old = r#"{"email":"a@example.com","password":"correct horse"}"#;
		let new = r#"{"email":"a@example.com","password":"battery staple"}"#;

		signed_up(&router, &emails, old).await;

		let unknown = r#"{"email":"b@example.com"}"#;
		let forgot = sent(&router, Method::POST, "/password-resets", old, "").await;
		let stranger = sent(&router, Method::POST, "/password-resets", unknown, "").await;
		let path = linked(&emails).replace("/reset-password?token=", "/password-resets/");
		let short = sent(&router, Method::POST, &path, r#"{"password":"short"}"#, "").await;
		let reset = sent(&router, Method::POST, &path, new, "").await;
		let reused = sent(&router, Method::POST, &path, new, "").await;

		assert_eq!(forgot.status(), StatusCode::ACCEPTED);
		assert_eq!(stranger.status(), StatusCode::ACCEPTED);
		assert_eq!(emails.lock().unwrap().len(), 2);
		assert_eq!(code(short).await, "invalid_password");
		assert_eq!(reset.status(), StatusCode::OK);
		assert_eq!(code(reused).await, "invalid_link");
		assert_eq!(
			sent(&router, Method::POST, "/sessions", new, "").await.status(),
			StatusCode::OK
		);
		assert_eq!(
			code(sent(&router, Method::POST, "/sessions", old, "").await).await,
			"invalid_credentials"
		);
	}

	async fn provider() -> Provider {
		let emails = r#"[{"email":"A@Example.com","primary":true,"verified":true}]"#;
		let routes = Router::new()
			.route("/token", post(|| async { r#"{"access_token":"token"}"# }))
			.route("/user", get(|| async { r#"{"id":42}"# }))
			.route("/emails", get(move || async move { emails }));

		Provider::fake(&served(routes).await)
	}

	#[tokio::test]
	async fn coming_back_from_a_provider_signs_in() {
		let Some(postgres) = Postgres::start() else { return };
		let (router, _) = started(&postgres, vec![provider().await]).await;

		let left = sent(&router, Method::GET, "/oauth/github", "", "").await;
		let state = cookie(&left);
		let back =
			format!("/oauth/github/callback?code=code&{}", state.replace(STATE_NAME, "state"));
		let returned = sent(&router, Method::GET, &back, "", &state).await;
		let account = sent(&router, Method::GET, "/account", "", &cookie(&returned)).await;
		let forged = sent(&router, Method::GET, &back, "", "atlas_oauth_state=other").await;

		assert!(
			location(&left).contains("/authorize?client_id=id&redirect_uri=http%3A%2F%2Fwebsite")
		);
		assert_eq!(location(&returned), "http://website/dashboard");
		assert_eq!(account.status(), StatusCode::OK);
		assert_eq!(location(&forged), "http://website/sign-in?error=github");
		assert_eq!(sent(&router, Method::GET, "/oauth/other", "", "").await.status(), 404);
	}

	#[tokio::test]
	async fn signing_in_needs_the_right_password() {
		let Some(postgres) = Postgres::start() else { return };
		let (router, emails) = started(&postgres, Vec::new()).await;
		let right = r#"{"email":"a@example.com","password":"correct horse"}"#;
		let wrong = r#"{"email":"a@example.com","password":"wrong horse"}"#;

		signed_up(&router, &emails, right).await;

		assert_eq!(
			sent(&router, Method::POST, "/sessions", right, "").await.status(),
			StatusCode::OK
		);
		assert_eq!(
			code(sent(&router, Method::POST, "/sessions", wrong, "").await).await,
			"invalid_credentials"
		);
	}

	#[tokio::test]
	async fn signing_up_refuses_what_it_cannot_use() {
		let Some(postgres) = Postgres::start() else { return };
		let (router, emails) = started(&postgres, Vec::new()).await;
		let taken = r#"{"email":"a@example.com","password":"correct horse"}"#;
		let short = r#"{"email":"b@example.com","password":"short"}"#;
		let malformed = r#"{"email":"not an email","password":"correct horse"}"#;

		signed_up(&router, &emails, taken).await;

		assert_eq!(
			code(sent(&router, Method::POST, "/accounts", taken, "").await).await,
			"email_taken"
		);
		assert_eq!(
			code(sent(&router, Method::POST, "/accounts", short, "").await).await,
			"invalid_password"
		);
		assert_eq!(
			code(sent(&router, Method::POST, "/accounts", malformed, "").await).await,
			"invalid_email"
		);
		assert_eq!(
			code(sent(&router, Method::POST, "/accounts", "{}", "").await).await,
			"invalid_body"
		);
	}
}
