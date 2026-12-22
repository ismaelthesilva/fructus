use std::{path::Path, sync::Arc};

use crate::{error::ApiResult, main_lib::AppState};
use axum::{extract::Query, routing::get, Extension, Json, Router};
use wealthfolio_core::fundamentals::{company_fundamentals, FundamentalsLookup};

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SymbolQuery {
    symbol: String,
    exchange_mic: Option<String>,
}

async fn get_fundamentals(
    Extension(state): Extension<Arc<AppState>>,
    Query(query): Query<SymbolQuery>,
) -> ApiResult<Json<FundamentalsLookup>> {
    let cache = Path::new(&state.data_root).join("cache");
    Ok(Json(
        company_fundamentals(&query.symbol, query.exchange_mic.as_deref(), &cache).await?,
    ))
}

pub fn router() -> Router {
    Router::new().route("/fundamentals", get(get_fundamentals))
}
