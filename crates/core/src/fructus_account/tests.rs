use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

#[derive(Default)]
struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn set_secret(&self, service: &str, secret: &str) -> Result<()> {
        self.0.lock().unwrap().insert(service.into(), secret.into());
        Ok(())
    }
    fn get_secret(&self, service: &str) -> Result<Option<String>> {
        Ok(self.0.lock().unwrap().get(service).cloned())
    }
    fn delete_secret(&self, service: &str) -> Result<()> {
        self.0.lock().unwrap().remove(service);
        Ok(())
    }
}

/// Answers each request with the next scripted reply and records its first line.
async fn service(replies: Vec<(u16, &'static str)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    tokio::spawn(async move {
        for (status, body) in replies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0; 8192];
            let read = socket.read(&mut request).await.unwrap();
            let text = String::from_utf8_lossy(&request[..read]).to_string();
            log.lock()
                .unwrap()
                .push(text.lines().next().unwrap_or_default().to_string());
            let response = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    (url, seen)
}

const TOKENS: &str = r#"{"accessToken":"a","refreshToken":"r1","expiresIn":900}"#;
const PRO: &str = r#"{"email":"ana@example.com","plan":"pro","currentPeriodEnd":null}"#;

fn login() -> AccountRequest {
    AccountRequest::Login {
        email: "Ana@example.com".into(),
        password: "a-long-password".into(),
        language: "en".into(),
    }
}

#[tokio::test]
async fn without_a_service_nothing_is_requested_or_limited() {
    let account = FructusAccount::with_url(Arc::new(MemoryStore::default()), None);
    let response = account.handle(login()).await.unwrap();
    assert!(!response.status.configured);
    assert!(response.error.is_none());
}

#[tokio::test]
async fn signing_in_stores_the_plan_and_status_reads_it_without_the_network() {
    let (url, seen) = service(vec![(200, TOKENS), (200, PRO)]).await;
    let store = Arc::new(MemoryStore::default());
    let account = FructusAccount::with_url(store.clone(), Some(url));

    let response = account.handle(login()).await.unwrap();
    assert_eq!(response.status.plan, Plan::Pro);
    let status = account.handle(AccountRequest::Status).await.unwrap().status;
    assert_eq!(status.email.as_deref(), Some("ana@example.com"));
    assert_eq!(seen.lock().unwrap().len(), 2);
    let stored = store.get_secret(FRUCTUS_ACCOUNT_KEY).unwrap().unwrap();
    assert!(!stored.contains("a-long-password"));
}

#[tokio::test]
async fn an_unreachable_service_keeps_the_plan_and_a_refused_token_signs_out() {
    let (url, _) = service(vec![
        (200, TOKENS),
        (200, PRO),
        (503, "down"),
        (401, r#"{"code":"unauthorized"}"#),
    ])
    .await;
    let account = FructusAccount::with_url(Arc::new(MemoryStore::default()), Some(url));
    account.handle(login()).await.unwrap();

    let offline = account.handle(AccountRequest::Refresh).await.unwrap();
    assert_eq!(offline.error.as_deref(), Some("offline"));
    assert_eq!(offline.status.plan, Plan::Pro);
    assert!(offline.status.stale);

    let refused = account.handle(AccountRequest::Refresh).await.unwrap();
    assert_eq!(refused.status.email, None);
    assert_eq!(refused.status.plan, Plan::Free);
}

#[tokio::test]
async fn an_old_confirmation_no_longer_grants_pro() {
    let store = Arc::new(MemoryStore::default());
    let old = Utc::now() - chrono::Duration::days(OFFLINE_DAYS + 1);
    let account = FructusAccount::with_url(store, Some("http://127.0.0.1:1".into()));
    account
        .save(&StoredAccount {
            refresh_token: "r".into(),
            email: "ana@example.com".into(),
            plan: Plan::Pro,
            current_period_end: None,
            cancel_at_period_end: false,
            checked_at: Some(old),
        })
        .unwrap();
    let status = account.handle(AccountRequest::Status).await.unwrap().status;
    assert_eq!(status.plan, Plan::Free);
}

#[tokio::test]
async fn a_checkout_link_that_is_not_secure_is_refused() {
    let (url, _) = service(vec![
        (200, TOKENS),
        (200, PRO),
        (200, TOKENS),
        (200, r#"{"url":"http://pay.example"}"#),
    ])
    .await;
    let account = FructusAccount::with_url(Arc::new(MemoryStore::default()), Some(url));
    account.handle(login()).await.unwrap();
    let response = account
        .handle(AccountRequest::Checkout {
            interval: Interval::Monthly,
        })
        .await
        .unwrap();
    assert_eq!(response.url, None);
    assert_eq!(response.error.as_deref(), Some("request_failed"));
}
