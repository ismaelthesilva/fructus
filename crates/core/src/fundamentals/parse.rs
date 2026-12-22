use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use serde_json::Value;

use super::{Fundamentals, Period};

const ANNUAL_DAYS: std::ops::RangeInclusive<i64> = 350..=380;
const QUARTER_DAYS: std::ops::RangeInclusive<i64> = 80..=100;
const YEARS_KEPT: usize = 10;
const QUARTERS_KEPT: usize = 12;

/// Companies changed tags over the years; earlier names win where both exist.
const REVENUE: &[&str] = &[
    "RevenueFromContractWithCustomerExcludingAssessedTax",
    "Revenues",
    "SalesRevenueNet",
];
const EQUITY: &[&str] = &[
    "StockholdersEquity",
    "StockholdersEquityIncludingPortionAttributableToNoncontrollingInterest",
];

pub(super) fn parse_tickers(json: &Value) -> HashMap<String, u64> {
    json.as_object()
        .into_iter()
        .flat_map(|companies| companies.values())
        .filter_map(|company| {
            Some((
                company["ticker"].as_str()?.to_ascii_uppercase(),
                company["cik_str"].as_u64()?,
            ))
        })
        .collect()
}

/// Values by closing date. A later filing restates an earlier one.
type Series = BTreeMap<String, f64>;

fn series(gaap: &Value, tags: &[&str], unit: &str, keep: impl Fn(Option<i64>) -> bool) -> Series {
    let mut merged = Series::new();
    for tag in tags {
        let mut found: BTreeMap<String, (String, f64)> = BTreeMap::new();
        for fact in gaap[tag]["units"][unit].as_array().into_iter().flatten() {
            let (Some(end), Some(value)) = (fact["end"].as_str(), fact["val"].as_f64()) else {
                continue;
            };
            let days = fact["start"].as_str().and_then(|start| {
                let start = start.parse::<NaiveDate>().ok()?;
                Some((end.parse::<NaiveDate>().ok()? - start).num_days())
            });
            if !keep(days) {
                continue;
            }
            let filed = fact["filed"].as_str().unwrap_or_default().to_string();
            match found.get(end) {
                Some((previous, _)) if *previous > filed => {}
                _ => {
                    found.insert(end.to_string(), (filed, value));
                }
            }
        }
        for (end, (_, value)) in found {
            merged.entry(end).or_insert(value);
        }
    }
    merged
}

fn periods(gaap: &Value, length: std::ops::RangeInclusive<i64>, kept: usize) -> Vec<Period> {
    let flow = |tags: &[&str], unit: &str| {
        series(gaap, tags, unit, |days| {
            days.is_some_and(|days| length.contains(&days))
        })
    };
    // Balance sheet facts are a single date, with no start.
    let balance = |tags: &[&str]| series(gaap, tags, "USD", |days| days.is_none());

    let revenue = flow(REVENUE, "USD");
    let operating_income = flow(&["OperatingIncomeLoss"], "USD");
    let net_income = flow(&["NetIncomeLoss"], "USD");
    let eps = flow(&["EarningsPerShareDiluted"], "USD/shares");
    let cash_flow = flow(&["NetCashProvidedByUsedInOperatingActivities"], "USD");
    let assets = balance(&["Assets"]);
    let liabilities = balance(&["Liabilities"]);
    let equity = balance(EQUITY);

    // A period exists where the income statement does.
    let mut ends: Vec<&String> = revenue.keys().chain(net_income.keys()).collect();
    ends.sort();
    ends.dedup();
    ends.iter()
        .rev()
        .take(kept)
        .map(|&end| Period {
            end: end.clone(),
            revenue: revenue.get(end).copied(),
            operating_income: operating_income.get(end).copied(),
            net_income: net_income.get(end).copied(),
            eps_diluted: eps.get(end).copied(),
            operating_cash_flow: cash_flow.get(end).copied(),
            assets: assets.get(end).copied(),
            liabilities: liabilities.get(end).copied(),
            equity: equity.get(end).copied(),
        })
        .collect()
}

/// `None` when the filer reports nothing in US GAAP dollars.
pub fn parse_company_facts(json: &Value) -> Option<Fundamentals> {
    let gaap = &json["facts"]["us-gaap"];
    let annual = periods(gaap, ANNUAL_DAYS, YEARS_KEPT);
    let quarterly = periods(gaap, QUARTER_DAYS, QUARTERS_KEPT);
    if annual.is_empty() && quarterly.is_empty() {
        return None;
    }
    let shares = series(
        &json["facts"]["dei"],
        &["EntityCommonStockSharesOutstanding"],
        "shares",
        |days| days.is_none(),
    );
    Some(Fundamentals {
        company: json["entityName"].as_str().unwrap_or_default().to_string(),
        annual,
        quarterly,
        shares_outstanding: shares.into_values().next_back(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fact(start: &str, end: &str, val: f64, filed: &str) -> Value {
        json!({ "start": start, "end": end, "val": val, "filed": filed })
    }

    #[test]
    fn keeps_full_years_and_quarters_apart_and_takes_restated_values() {
        let facts = json!({
            "entityName": "Example Inc.",
            "facts": {
                "us-gaap": {
                    "Revenues": { "units": { "USD": [
                        fact("2024-01-01", "2024-12-31", 100.0, "2025-02-01"),
                        fact("2024-01-01", "2024-12-31", 110.0, "2026-02-01"),
                        fact("2025-01-01", "2025-03-31", 30.0, "2025-05-01"),
                        // Year to date: neither a quarter nor a year.
                        fact("2025-01-01", "2025-06-30", 70.0, "2025-08-01"),
                    ] } },
                    "SalesRevenueNet": { "units": { "USD": [
                        fact("2023-01-01", "2023-12-31", 90.0, "2024-02-01"),
                    ] } },
                    "Assets": { "units": { "USD": [
                        { "end": "2024-12-31", "val": 500.0, "filed": "2025-02-01" }
                    ] } }
                },
                "dei": { "EntityCommonStockSharesOutstanding": { "units": { "shares": [
                    { "end": "2024-01-31", "val": 9.0, "filed": "2024-02-01" },
                    { "end": "2025-01-31", "val": 10.0, "filed": "2025-02-01" }
                ] } } }
            }
        });

        let result = parse_company_facts(&facts).unwrap();

        let annual: Vec<_> = result
            .annual
            .iter()
            .map(|p| (p.end.as_str(), p.revenue, p.assets))
            .collect();
        assert_eq!(
            annual,
            [
                ("2024-12-31", Some(110.0), Some(500.0)),
                ("2023-12-31", Some(90.0), None)
            ]
        );
        assert_eq!(result.quarterly.len(), 1);
        assert_eq!(result.quarterly[0].revenue, Some(30.0));
        assert_eq!(result.shares_outstanding, Some(10.0));
    }

    #[test]
    fn a_filer_without_us_gaap_figures_has_no_fundamentals() {
        assert!(parse_company_facts(&json!({ "facts": { "ifrs-full": {} } })).is_none());
    }

    #[test]
    fn reads_the_ticker_list() {
        let list = json!({ "0": { "cik_str": 320193, "ticker": "AAPL", "title": "Apple Inc." } });
        assert_eq!(parse_tickers(&list).get("AAPL"), Some(&320193));
    }
}
