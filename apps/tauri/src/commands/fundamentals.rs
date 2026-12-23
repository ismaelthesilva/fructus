use tauri::{AppHandle, Manager};
use wealthfolio_core::fundamentals::{company_fundamentals, FundamentalsLookup};

#[tauri::command]
pub async fn get_fundamentals(
    app: AppHandle,
    symbol: String,
    exchange_mic: Option<String>,
) -> Result<FundamentalsLookup, String> {
    let cache = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    company_fundamentals(&symbol, exchange_mic.as_deref(), &cache)
        .await
        .map_err(|e| e.public_error().error_code)
}
