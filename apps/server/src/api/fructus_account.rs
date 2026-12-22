use std::sync::Arc;

use crate::{error::ApiResult, main_lib::AppState};
use axum::{routing::post, Json, Router};
use wealthfolio_core::fructus_account::{AccountRequest, AccountResponse, FructusAccount};

#[derive(serde::Deserialize)]
struct Body {
    request: AccountRequest,
}

async fn fructus_account(
    axum::Extension(state): axum::Extension<Arc<AppState>>,
    Json(body): Json<Body>,
) -> ApiResult<Json<AccountResponse>> {
    let account = FructusAccount::new(state.secret_store.clone());
    Ok(Json(account.handle(body.request).await?))
}

pub fn router() -> Router {
    Router::new().route("/fructus-account", post(fructus_account))
}
