use wealthfolio_core::fundamentals::{company_fundamentals, FundamentalsLookup};

#[tauri::command]
pub async fn get_fundamentals(symbol: String) -> Result<FundamentalsLookup, String> {
    company_fundamentals(&symbol)
        .await
        .map_err(|e| e.public_error().error_code)
}
