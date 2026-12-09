use reqwest::Client;
use serde_json::json;

use crate::oauth::client;

const RESEND: &str = "https://api.resend.com/emails";

pub struct Mailer {
	key: String,
	from: String,
	address: String,
	client: Client,
}

impl Mailer {
	pub fn new(key: String, from: String) -> Mailer {
		Mailer { key, from, address: RESEND.to_string(), client: client() }
	}

	pub async fn send(&self, to: &str, subject: &str, text: &str) -> Result<(), String> {
		if self.key.is_empty() {
			println!("an email for {to} wasn't sent because ATLAS_RESEND_KEY isn't set:\n{text}");

			return Ok(());
		}

		let email = json!({"from": self.from, "to": [to], "subject": subject, "text": text});
		let request = self.client.post(&self.address).bearer_auth(&self.key).json(&email);
		let response = request.send().await.map_err(|error| error.to_string())?;

		response.error_for_status().map(|_| ()).map_err(|error| error.to_string())
	}

	#[cfg(test)]
	pub fn fake(address: &str) -> Mailer {
		let (key, from) = ("key".to_string(), "Atlas <hello@example.com>".to_string());

		Mailer { key, from, address: format!("{address}/emails"), client: client() }
	}
}
