//! Fructus account and plan, held by the optional accounts service.
//!
//! Only the email, password and verification codes are sent there, never
//! financial data. Without a configured service this module makes no request
//! and the app applies no plan limits.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::errors::Result;
use crate::secrets::{SecretStore, FRUCTUS_ACCOUNT_KEY};

const URL_VARIABLE: &str = "FRUCTUS_ACCOUNTS_URL";
/// How long the last known plan holds while the service cannot be reached.
const OFFLINE_DAYS: i64 = 30;
const TIMEOUT: Duration = Duration::from_secs(15);

/// A refresh token works once, and using one twice ends every session. Calls
/// therefore take turns.
static SESSION_LOCK: LazyLock<tokio::sync::Mutex<()>> = LazyLock::new(Default::default);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Plan {
    #[default]
    Free,
    Pro,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Interval {
    Monthly,
    Annual,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AccountRequest {
    /// The stored account, without any request.
    Status,
    /// The account as the service reports it now.
    Refresh,
    Register {
        email: String,
        password: String,
        language: String,
    },
    VerifyEmail {
        email: String,
        password: String,
        code: String,
    },
    ResendCode {
        email: String,
        language: String,
    },
    Login {
        email: String,
        password: String,
        language: String,
    },
    ForgotPassword {
        email: String,
        language: String,
    },
    ResetPassword {
        email: String,
        code: String,
        password: String,
    },
    Logout,
    Checkout {
        interval: Interval,
    },
    Portal,
    DeleteAccount {
        password: String,
    },
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStatus {
    /// Whether this build or server points at an accounts service.
    pub configured: bool,
    pub email: Option<String>,
    pub plan: Plan,
    pub current_period_end: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
    /// The plan was not confirmed by the service in this call.
    pub stale: bool,
}

#[derive(Debug, Serialize)]
pub struct AccountResponse {
    pub status: AccountStatus,
    /// A payment or billing page to open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// A code the interface translates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredAccount {
    refresh_token: String,
    email: String,
    plan: Plan,
    current_period_end: Option<DateTime<Utc>>,
    cancel_at_period_end: bool,
    checked_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tokens {
    access_token: String,
    refresh_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Me {
    email: String,
    plan: Plan,
    current_period_end: Option<DateTime<Utc>>,
    #[serde(default)]
    cancel_at_period_end: bool,
}

/// The configured service address: the environment first, then the address
/// compiled into the app. Plain HTTP is accepted only for this machine.
pub fn configured_url() -> Option<String> {
    let url = std::env::var(URL_VARIABLE)
        .ok()
        .or_else(|| option_env!("FRUCTUS_ACCOUNTS_URL").map(str::to_string))?;
    let url = url.trim().trim_end_matches('/');
    let local = ["http://localhost", "http://127.0.0.1"]
        .iter()
        .any(|prefix| {
            url.strip_prefix(prefix)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
        });
    (url.starts_with("https://") || local).then(|| url.to_string())
}

pub struct FructusAccount {
    secrets: Arc<dyn SecretStore>,
    base_url: Option<String>,
}

impl FructusAccount {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        Self::with_url(secrets, configured_url())
    }

    fn with_url(secrets: Arc<dyn SecretStore>, base_url: Option<String>) -> Self {
        Self { secrets, base_url }
    }

    pub async fn handle(&self, request: AccountRequest) -> Result<AccountResponse> {
        let Some(base) = self.base_url.clone() else {
            return Ok(AccountResponse {
                status: AccountStatus::default(),
                url: None,
                error: None,
            });
        };
        let _turn = SESSION_LOCK.lock().await;
        let mut url = None;
        let mut stale = true;
        let error = match self.perform(&base, request, &mut url, &mut stale).await {
            Ok(()) => None,
            Err(Failure::Code(code)) => Some(code),
            Err(Failure::Store(error)) => return Err(error),
        };
        Ok(AccountResponse {
            status: self.stored_status(stale)?,
            url,
            error,
        })
    }

    async fn perform(
        &self,
        base: &str,
        request: AccountRequest,
        url: &mut Option<String>,
        stale: &mut bool,
    ) -> std::result::Result<(), Failure> {
        use AccountRequest as R;
        let auth = |path: &str| format!("{base}/api/v1/auth/{path}");
        match request {
            R::Status => {}
            R::Refresh => {
                if self.load()?.is_some() {
                    self.sync(base).await?;
                    *stale = false;
                }
            }
            R::Register {
                email,
                password,
                language,
            } => {
                let body = json!({ "email": email, "password": password, "language": language });
                let answer = send(client().post(auth("register")).json(&body)).await?;
                if answer["emailSent"] == false {
                    return Err(Failure::code("email_not_sent"));
                }
            }
            R::VerifyEmail {
                email,
                password,
                code,
            } => {
                let body = json!({ "email": email, "password": password, "code": code });
                let answer = send(client().post(auth("verify-email")).json(&body)).await?;
                self.sign_in(base, &email, answer).await?;
                *stale = false;
            }
            R::ResendCode { email, language } => {
                let body = json!({ "email": email, "language": language });
                send(client().post(auth("verify-email/resend")).json(&body)).await?;
            }
            R::Login {
                email,
                password,
                language,
            } => {
                let body = json!({ "email": email, "password": password, "language": language });
                let answer = send(client().post(auth("login")).json(&body)).await?;
                self.sign_in(base, &email, answer).await?;
                *stale = false;
            }
            R::ForgotPassword { email, language } => {
                let body = json!({ "email": email, "language": language });
                send(client().post(auth("forgot-password")).json(&body)).await?;
            }
            R::ResetPassword {
                email,
                code,
                password,
            } => {
                let body = json!({ "email": email, "code": code, "password": password });
                let answer = send(client().post(auth("reset-password")).json(&body)).await?;
                self.sign_in(base, &email, answer).await?;
                *stale = false;
            }
            R::Logout => {
                if let Some(account) = self.load()? {
                    let body = json!({ "refreshToken": account.refresh_token });
                    // Signing out on this device does not depend on the network.
                    let _ = send(client().post(auth("logout")).json(&body)).await;
                    self.secrets.delete_secret(FRUCTUS_ACCOUNT_KEY)?;
                }
            }
            R::Checkout { interval } => {
                let token = self.access_token(base).await?;
                let request = client()
                    .post(format!("{base}/api/v1/billing/checkout"))
                    .bearer_auth(token)
                    .json(&json!({ "interval": interval }));
                *url = Some(page_url(send(request).await?)?);
            }
            R::Portal => {
                let token = self.access_token(base).await?;
                let request = client()
                    .post(format!("{base}/api/v1/billing/portal"))
                    .bearer_auth(token);
                *url = Some(page_url(send(request).await?)?);
            }
            R::DeleteAccount { password } => {
                let token = self.access_token(base).await?;
                let request = client()
                    .delete(format!("{base}/api/v1/me"))
                    .bearer_auth(token)
                    .json(&json!({ "password": password }));
                send(request).await?;
                self.secrets.delete_secret(FRUCTUS_ACCOUNT_KEY)?;
            }
        }
        Ok(())
    }

    async fn sign_in(
        &self,
        base: &str,
        email: &str,
        answer: Value,
    ) -> std::result::Result<(), Failure> {
        let tokens: Tokens = parse(answer)?;
        self.save(&StoredAccount {
            refresh_token: tokens.refresh_token,
            email: email.trim().to_lowercase(),
            plan: Plan::Free,
            current_period_end: None,
            cancel_at_period_end: false,
            checked_at: None,
        })?;
        self.read_account(base, &tokens.access_token).await
    }

    /// Trades the stored refresh token for an access token, keeping the new one.
    async fn access_token(&self, base: &str) -> std::result::Result<String, Failure> {
        let mut account = self.load()?.ok_or_else(|| Failure::code("unauthorized"))?;
        let request = client()
            .post(format!("{base}/api/v1/auth/refresh"))
            .json(&json!({ "refreshToken": account.refresh_token }));
        match send(request).await {
            Ok(answer) => {
                let tokens: Tokens = parse(answer)?;
                account.refresh_token = tokens.refresh_token;
                self.save(&account)?;
                Ok(tokens.access_token)
            }
            Err(Failure::Code(code)) if code == "unauthorized" => {
                self.secrets.delete_secret(FRUCTUS_ACCOUNT_KEY)?;
                Err(Failure::Code(code))
            }
            Err(failure) => Err(failure),
        }
    }

    async fn sync(&self, base: &str) -> std::result::Result<(), Failure> {
        let token = self.access_token(base).await?;
        self.read_account(base, &token).await
    }

    async fn read_account(&self, base: &str, token: &str) -> std::result::Result<(), Failure> {
        let request = client().get(format!("{base}/api/v1/me")).bearer_auth(token);
        let me: Me = parse(send(request).await?)?;
        let mut account = self.load()?.ok_or_else(|| Failure::code("unauthorized"))?;
        account.email = me.email;
        account.plan = me.plan;
        account.current_period_end = me.current_period_end;
        account.cancel_at_period_end = me.cancel_at_period_end;
        account.checked_at = Some(Utc::now());
        self.save(&account)?;
        Ok(())
    }

    fn load(&self) -> Result<Option<StoredAccount>> {
        // An unreadable entry counts as signed out; signing in replaces it.
        Ok(self
            .secrets
            .get_secret(FRUCTUS_ACCOUNT_KEY)?
            .and_then(|value| serde_json::from_str(&value).ok()))
    }

    fn save(&self, account: &StoredAccount) -> Result<()> {
        let value = serde_json::to_string(account)?;
        self.secrets.set_secret(FRUCTUS_ACCOUNT_KEY, &value)
    }

    fn stored_status(&self, stale: bool) -> Result<AccountStatus> {
        let mut status = AccountStatus {
            configured: true,
            stale,
            ..Default::default()
        };
        if let Some(account) = self.load()? {
            let fresh = account
                .checked_at
                .is_some_and(|at| Utc::now() - at < chrono::Duration::days(OFFLINE_DAYS));
            status.email = Some(account.email);
            if fresh {
                status.plan = account.plan;
                status.current_period_end = account.current_period_end;
                status.cancel_at_period_end = account.cancel_at_period_end;
            }
        }
        Ok(status)
    }
}

enum Failure {
    Code(String),
    Store(crate::Error),
}

impl Failure {
    fn code(code: &str) -> Self {
        Self::Code(code.to_string())
    }
}

impl From<crate::Error> for Failure {
    fn from(error: crate::Error) -> Self {
        Self::Store(error)
    }
}

fn client() -> reqwest::Client {
    wealthfolio_http::client()
}

/// The JSON answer, or the service's error code. Request details are never
/// logged: they carry passwords and tokens.
async fn send(request: reqwest::RequestBuilder) -> std::result::Result<Value, Failure> {
    let response = request
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|_| Failure::code("offline"))?;
    let status = response.status();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(body);
    }
    if status.is_server_error() && body["code"].is_null() {
        return Err(Failure::code("offline"));
    }
    Err(Failure::code(
        body["code"].as_str().unwrap_or("request_failed"),
    ))
}

fn parse<T: serde::de::DeserializeOwned>(value: Value) -> std::result::Result<T, Failure> {
    serde_json::from_value(value).map_err(|_| Failure::code("request_failed"))
}

/// Only a secure page is opened.
fn page_url(answer: Value) -> std::result::Result<String, Failure> {
    answer["url"]
        .as_str()
        .filter(|url| url.starts_with("https://"))
        .map(str::to_string)
        .ok_or_else(|| Failure::code("request_failed"))
}

#[cfg(test)]
mod tests;
