use reqwest::{Certificate, Client, Url};
use serde_json::Value;

const AGENT: &str = "atlas-server";

pub struct Provider {
	pub name: &'static str,
	id: String,
	secret: String,
	scope: &'static str,
	authorize: String,
	exchange: String,
	profile: String,
	emails: Option<String>,
	client: Client,
}

pub struct Identity {
	pub id: String,
	pub email: String,
}

impl Provider {
	pub fn github(id: String, secret: String) -> Provider {
		Provider {
			name: "github",
			id,
			secret,
			scope: "read:user user:email",
			authorize: "https://github.com/login/oauth/authorize".to_string(),
			exchange: "https://github.com/login/oauth/access_token".to_string(),
			profile: "https://api.github.com/user".to_string(),
			emails: Some("https://api.github.com/user/emails".to_string()),
			client: client(),
		}
	}

    pub fn google(id: String, secret: String) -> Provider {
		Provider {
			name: "google",
			id,
			secret,
			scope: "openid email",
			authorize: "https://accounts.google.com/o/oauth2/v2/auth".to_string(),
			exchange: "https://oauth2.googleapis.com/token".to_string(),
			profile: "https://openidconnect.googleapis.com/v1/userinfo".to_string(),
			emails: None,
			client: client(),
		}
	}

	pub fn address(&self, state: &str, redirect: &str) -> String {
		let parameters = [
			("client_id", self.id.as_str()),
			("redirect_uri", redirect),
			("scope", self.scope),
			("state", state),
			("response_type", "code"),
		];
		let address = Url::parse_with_params(&self.authorize, parameters);

		address.expect("the provider's address is a URL").to_string()
	}

	pub async fn identity(&self, code: &str, redirect: &str) -> Result<Identity, String> {
		let form = [
			("client_id", self.id.as_str()),
			("client_secret", self.secret.as_str()),
			("code", code),
			("redirect_uri", redirect),
			("grant_type", "authorization_code"),
		];
		let exchange = self.client.post(&self.exchange).header("accept", "application/json");
		let exchanged: Value = read(exchange.form(&form)).await?;
		let token = exchanged["access_token"].as_str().ok_or("the code wasn't accepted")?;
		let profile = self.fetched(&self.profile, token).await?;
		let id = named(&profile["id"]).or_else(|| named(&profile["sub"]));
		let listed = match &self.emails {
			Some(emails) => Some(self.fetched(emails, token).await?),
			None => None,
		};
		let email = match &listed {
			Some(listed) => primary(listed),
			None => profile["email"].as_str().filter(|_| profile["email_verified"] == true),
		}
		.map(str::to_lowercase);

		match (id, email) {
			(Some(id), Some(email)) => Ok(Identity { id, email }),
			_ => Err("the account has no verified email address".to_string()),
		}
	}

	async fn fetched(&self, address: &str, token: &str) -> Result<Value, String> {
		read(self.client.get(address).bearer_auth(token).header("accept", "application/json")).await
	}

	#[cfg(test)]
	pub fn fake(address: &str) -> Provider {
		Provider {
			name: "github",
			id: "id".to_string(),
			secret: "secret".to_string(),
			scope: "",
			authorize: format!("{address}/authorize"),
			exchange: format!("{address}/token"),
			profile: format!("{address}/user"),
			emails: Some(format!("{address}/emails")),
			client: client(),
		}
	}
}

async fn read(request: reqwest::RequestBuilder) -> Result<Value, String> {
	let response = request.send().await.map_err(|error| error.to_string())?;
	let response = response.error_for_status().map_err(|error| error.to_string())?;

	response.json().await.map_err(|error| error.to_string())
}

fn primary(emails: &Value) -> Option<&str> {
	let emails = emails.as_array()?;
	let primary = emails.iter().find(|email| email["primary"] == true && email["verified"] == true);

	primary?["email"].as_str()
}

fn named(value: &Value) -> Option<String> {
	value.as_str().map(str::to_string).or_else(|| value.as_u64().map(|number| number.to_string()))
}

pub fn client() -> Client {
	let _ = rustls::crypto::ring::default_provider().install_default();
	let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS;
	let roots = roots.iter().filter_map(|root| Certificate::from_der(root).ok());
	let client = Client::builder().user_agent(AGENT).tls_certs_only(roots);

	client.build().expect("an HTTP client can be built")
}
