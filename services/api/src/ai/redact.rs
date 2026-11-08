//! Secret and identifier redaction for AI execution records.
//!
//! Request construction may legitimately include synthetic learner text, but
//! credentials, bearer tokens and values under sensitive keys must never be
//! persisted in prompts, provider metadata, run records or reports.

use serde_json::Value;

const REDACTED: &str = "[redacted]";

#[derive(Debug, Clone, Default)]
pub struct Redactor {
    secrets: Vec<String>,
}

impl Redactor {
    pub fn new(secrets: Vec<String>) -> Self {
        let mut cleaned: Vec<String> = secrets
            .into_iter()
            .map(|secret| secret.trim().to_owned())
            .filter(|secret| secret.len() >= 8)
            .collect();
        cleaned.sort();
        cleaned.dedup();
        Self { secrets: cleaned }
    }

    /// Collect values of environment variables whose names conventionally hold
    /// credentials. Values shorter than eight characters are ignored because
    /// replacing them would corrupt ordinary text.
    pub fn from_env() -> Self {
        let secrets = std::env::vars()
            .filter(|(key, _)| {
                let key = key.to_ascii_uppercase();
                key.ends_with("_API_KEY")
                    || key.ends_with("_TOKEN")
                    || key.ends_with("_SECRET")
                    || key.ends_with("_PASSWORD")
            })
            .map(|(_, value)| value)
            .collect();
        Self::new(secrets)
    }

    pub fn redact(&self, text: &str) -> String {
        let mut output = text.to_owned();
        for secret in &self.secrets {
            if !secret.is_empty() {
                output = output.replace(secret, REDACTED);
            }
        }
        output = redact_bearer_tokens(&output);
        redact_sk_tokens(&output)
    }

    /// Redact a JSON document in place. Sensitive key names are replaced
    /// wholesale; string values and object keys are also scanned for known
    /// secrets and token patterns.
    pub fn redact_json(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.redact(text),
            Value::Array(items) => {
                for item in items {
                    self.redact_json(item);
                }
            }
            Value::Object(map) => {
                let keys: Vec<String> = map.keys().cloned().collect();
                for key in keys {
                    let sensitive = is_sensitive_key(&key);
                    if sensitive {
                        if let Some(entry) = map.get_mut(&key) {
                            *entry = Value::String(REDACTED.to_owned());
                        }
                    } else if let Some(entry) = map.get_mut(&key) {
                        self.redact_json(entry);
                    }
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}

fn is_sensitive_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    matches!(
        key.as_str(),
        "api_key"
            | "apikey"
            | "authorization"
            | "access_token"
            | "refresh_token"
            | "token"
            | "secret"
            | "password"
            | "credential"
            | "credentials"
            | "x-api-key"
    ) || key.ends_with("_api_key")
        || key.ends_with("_secret")
        || key.ends_with("_password")
}

fn redact_bearer_tokens(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some(relative) = lower[cursor..].find("bearer ") {
        let start = cursor + relative;
        output.push_str(&text[cursor..start]);
        output.push_str("Bearer ");
        let token_start = start + "bearer ".len();
        let token_end = text[token_start..]
            .find(|character: char| {
                character.is_whitespace() || character == '"' || character == ','
            })
            .map(|offset| token_start + offset)
            .unwrap_or(text.len());
        if token_end > token_start {
            output.push_str(REDACTED);
        }
        cursor = token_end;
    }
    output.push_str(&text[cursor..]);
    output
}

fn redact_sk_tokens(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some(relative) = text[cursor..].find("sk-") {
        let start = cursor + relative;
        output.push_str(&text[cursor..start]);
        let token_end = text[start..]
            .find(|character: char| {
                !(character.is_ascii_alphanumeric() || character == '-' || character == '_')
            })
            .map(|offset| start + offset)
            .unwrap_or(text.len());
        if token_end.saturating_sub(start) >= 10 {
            output.push_str(REDACTED);
            cursor = token_end;
        } else {
            output.push_str("sk-");
            cursor = start + 3;
        }
    }
    output.push_str(&text[cursor..]);
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn configured_secrets_are_removed() {
        let redactor = Redactor::new(vec!["super-secret-value".to_owned()]);
        let redacted = redactor.redact("key=super-secret-value&ok=1");
        assert_eq!(redacted, "key=[redacted]&ok=1");
    }

    #[test]
    fn bearer_and_api_key_shaped_tokens_are_removed() {
        let redactor = Redactor::default();
        let redacted =
            redactor.redact("Authorization: Bearer abcdef123456 and sk-abcdef1234567890");
        assert!(!redacted.contains("abcdef123456"));
        assert!(!redacted.contains("sk-abcdef"));
        assert_eq!(redacted.matches("[redacted]").count(), 2);
    }

    #[test]
    fn sensitive_json_keys_are_replaced_recursively() {
        let redactor = Redactor::default();
        let mut value = json!({
            "provider": {"api_key": "abc", "model": "m"},
            "items": [{"token": "xyz"}],
            "nested": {"note": "Bearer abcdefghijkl"}
        });
        redactor.redact_json(&mut value);

        assert_eq!(value["provider"]["api_key"], "[redacted]");
        assert_eq!(value["provider"]["model"], "m");
        assert_eq!(value["items"][0]["token"], "[redacted]");
        assert!(
            !value["nested"]["note"]
                .as_str()
                .unwrap()
                .contains("abcdefghijkl")
        );
    }

    #[test]
    fn short_secrets_are_not_treated_as_credentials() {
        let redactor = Redactor::new(vec!["abc".to_owned()]);
        assert_eq!(redactor.redact("abc is ordinary"), "abc is ordinary");
    }
}
