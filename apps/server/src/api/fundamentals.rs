use crate::error::ApiResult;
use axum::{extract::Query, routing::get, Json, Router};
use wealthfolio_core::fundamentals::{company_fundamentals, FundamentalsLookup};

#[derive(serde::Deserialize)]
struct SymbolQuery {
    symbol: String,
}

async fn get_fundamentals(Query(query): Query<SymbolQuery>) -> ApiResult<Json<FundamentalsLookup>> {
    Ok(Json(company_fundamentals(&query.symbol).await?))
}

pub fn router() -> Router {
    Router::new().route("/fundamentals", get(get_fundamentals))
}
