//! Company statements, fetched when the user opens a company.
//!
//! US listings come from SEC EDGAR (US GAAP filers in US dollars): nothing is
//! stored and the request carries only a company number. Brazilian listings come
//! from the CVM open data archives, see `cvm`.

mod cvm;
mod parse;

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::OnceCell;

use crate::errors::{Error, Result, ValidationError};

pub use parse::parse_company_facts;

const TICKERS_URL: &str = "https://www.sec.gov/files/company_tickers.json";
const FACTS_URL: &str = "https://data.sec.gov/api/xbrl/companyfacts";
/// The SEC asks automated clients to name themselves and a contact. Set this
/// to "App name contact@example.com".
const USER_AGENT_VARIABLE: &str = "FRUCTUS_SEC_USER_AGENT";
/// The exchange code of B3, whose companies file with the CVM.
const B3: &str = "BVMF";
const TIMEOUT: Duration = Duration::from_secs(30);

static TICKERS: OnceCell<HashMap<String, u64>> = OnceCell::const_new();

/// One fiscal year or quarter, identified by its closing date.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub end: String,
    pub revenue: Option<f64>,
    pub operating_income: Option<f64>,
    pub net_income: Option<f64>,
    pub eps_diluted: Option<f64>,
    pub operating_cash_flow: Option<f64>,
    pub assets: Option<f64>,
    pub liabilities: Option<f64>,
    pub equity: Option<f64>,
    pub depreciation: Option<f64>,
    pub financial_result: Option<f64>,
    pub income_taxes: Option<f64>,
    pub discontinued: Option<f64>,
    /// Cash and short-term investments.
    pub cash: Option<f64>,
    pub debt: Option<f64>,
    pub dividends_per_share: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fundamentals {
    pub company: String,
    pub currency: String,
    /// Newest first.
    pub annual: Vec<Period>,
    pub quarterly: Vec<Period>,
    /// The last twelve months, when newer than the last full year.
    pub trailing: Option<Period>,
    pub shares_outstanding: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FundamentalsLookup {
    /// Whether a contact for the SEC is set. Without one nothing is requested.
    pub configured: bool,
    /// `None` when the SEC lists no US GAAP filer for this symbol.
    pub fundamentals: Option<Fundamentals>,
}

pub async fn company_fundamentals(
    symbol: &str,
    exchange_mic: Option<&str>,
    cache_dir: &Path,
) -> Result<FundamentalsLookup> {
    let symbol = normalize_symbol(symbol)?;
    if exchange_mic == Some(B3) {
        return Ok(FundamentalsLookup {
            configured: true,
            fundamentals: cvm::company(&symbol, cache_dir).await?,
        });
    }
    let Some(agent) = contact_agent() else {
        return Ok(FundamentalsLookup {
            configured: false,
            fundamentals: None,
        });
    };
    let tickers = TICKERS
        .get_or_try_init(|| async {
            let list = get_json(TICKERS_URL, &agent).await?;
            let map = parse::parse_tickers(&list.unwrap_or_default());
            // An empty list must not be remembered as the answer.
            if map.is_empty() {
                Err(unavailable())
            } else {
                Ok(map)
            }
        })
        .await?;
    let fundamentals = match tickers.get(&symbol) {
        Some(cik) => get_json(&facts_url(*cik), &agent)
            .await?
            .as_ref()
            .and_then(parse_company_facts),
        None => None,
    };
    Ok(FundamentalsLookup {
        configured: true,
        fundamentals,
    })
}

fn facts_url(cik: u64) -> String {
    format!("{FACTS_URL}/CIK{cik:010}.json")
}

/// The SEC refuses the ticker list to clients that give no contact address.
fn contact_agent() -> Option<String> {
    std::env::var(USER_AGENT_VARIABLE)
        .ok()
        .or_else(|| option_env!("FRUCTUS_SEC_USER_AGENT").map(str::to_string))
        .filter(|agent| agent.contains('@'))
}

/// EDGAR writes share classes with a dash: BRK.B is BRK-B.
fn normalize_symbol(symbol: &str) -> Result<String> {
    let symbol = symbol.trim().to_ascii_uppercase().replace('.', "-");
    let valid = (1..=10).contains(&symbol.len())
        && symbol
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    if valid {
        Ok(symbol)
    } else {
        Err(Error::Validation(ValidationError::InvalidInput(
            "Invalid symbol".to_string(),
        )))
    }
}

fn unavailable() -> Error {
    Error::Unexpected("SEC EDGAR is unavailable".to_string())
}

/// `None` for a company with no filings (404).
async fn get_json(url: &str, agent: &str) -> Result<Option<Value>> {
    let response = wealthfolio_http::client()
        .get(url)
        .header(reqwest::header::USER_AGENT, agent)
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(|_| unavailable())?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(unavailable());
    }
    response.json().await.map(Some).map_err(|_| unavailable())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_are_normalized_and_anything_else_is_refused() {
        assert_eq!(normalize_symbol(" brk.b ").unwrap(), "BRK-B");
        assert!(normalize_symbol("../etc").is_err());
        assert!(normalize_symbol("").is_err());
    }

    /// Reads Apple's real filings; run by hand with `--ignored`.
    #[tokio::test]
    #[ignore = "uses the network"]
    async fn live_apple_filings() {
        let facts = get_json(&facts_url(320193), "Fructus")
            .await
            .unwrap()
            .unwrap();
        let result = parse_company_facts(&facts).unwrap();
        println!("{} shares={:?}", result.company, result.shares_outstanding);
        println!("TTM {:?}", result.trailing);
        for period in result.annual.iter().take(3) {
            println!("{period:?}");
        }
        for period in result.quarterly.iter().take(3) {
            println!("Q {period:?}");
        }
    }
}
