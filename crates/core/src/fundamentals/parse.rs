use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::NaiveDate;
use serde_json::Value;

use super::{Fundamentals, Period};

const ANNUAL_DAYS: std::ops::RangeInclusive<i64> = 350..=380;
const QUARTER_DAYS: std::ops::RangeInclusive<i64> = 80..=100;
const YEARS_KEPT: usize = 10;
const QUARTERS_KEPT: usize = 12;
/// Year-to-date windows: anything from one quarter to just short of a year.
const YTD_DAYS: std::ops::RangeInclusive<i64> = 80..=290;

/// Companies changed tags over the years; earlier names win where both exist.
const REVENUE: &[&str] = &[
    "RevenueFromContractWithCustomerExcludingAssessedTax",
    "Revenues",
    "SalesRevenueNet",
];
const OPERATING_INCOME: &[&str] = &["OperatingIncomeLoss"];
const NET_INCOME: &[&str] = &["NetIncomeLoss"];
const EPS: &[&str] = &["EarningsPerShareDiluted"];
const CASH_FLOW: &[&str] = &["NetCashProvidedByUsedInOperatingActivities"];
const DEPRECIATION: &[&str] = &[
    "DepreciationDepletionAndAmortization",
    "DepreciationAndAmortization",
    "DepreciationAmortizationAndAccretionNet",
    // Microsoft and Alphabet report no combined figure. Leaving amortization out
    // understates EBITDA, which only makes the debt pillar stricter.
    "Depreciation",
];
const FINANCIAL_RESULT: &[&str] = &["NonoperatingIncomeExpense"];
const INCOME_TAXES: &[&str] = &["IncomeTaxExpenseBenefit"];
const DISCONTINUED: &[&str] = &["IncomeLossFromDiscontinuedOperationsNetOfTax"];
const DIVIDENDS_PER_SHARE: &[&str] = &[
    "CommonStockDividendsPerShareDeclared",
    "CommonStockDividendsPerShareCashPaid",
];
const CASH: &[&str] = &[
    "CashAndCashEquivalentsAtCarryingValue",
    "CashCashEquivalentsRestrictedCashAndRestrictedCashEquivalents",
];
const SHORT_INVESTMENTS: &[&str] = &["ShortTermInvestments", "MarketableSecuritiesCurrent"];
const LONG_DEBT: &[&str] = &[
    "LongTermDebtNoncurrent",
    "LongTermDebtAndCapitalLeaseObligations",
];
const TOTAL_LONG_DEBT: &[&str] = &[
    "LongTermDebt",
    "LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities",
];
/// Already includes short-term borrowings.
const DEBT_CURRENT: &[&str] = &["DebtCurrent"];
const LONG_DEBT_CURRENT: &[&str] = &[
    "LongTermDebtCurrent",
    "LongTermDebtAndCapitalLeaseObligationsCurrent",
];
const SHORT_BORROWINGS: &[&str] = &["CommercialPaper", "ShortTermBorrowings"];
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

/// One reported value: a window of time, or a single date when `start` is absent.
struct Fact {
    start: Option<NaiveDate>,
    end: NaiveDate,
    value: f64,
}

impl Fact {
    fn days(&self) -> Option<i64> {
        self.start.map(|start| (self.end - start).num_days())
    }
}

fn facts(gaap: &Value, tag: &str, unit: &str) -> Vec<Fact> {
    let mut latest: BTreeMap<(Option<NaiveDate>, NaiveDate), (&str, f64)> = BTreeMap::new();
    for fact in gaap[tag]["units"][unit].as_array().into_iter().flatten() {
        let date = |key: &str| fact[key].as_str()?.parse::<NaiveDate>().ok();
        let (Some(end), Some(value)) = (date("end"), fact["val"].as_f64()) else {
            continue;
        };
        let filed = fact["filed"].as_str().unwrap_or_default();
        let entry = latest.entry((date("start"), end)).or_insert((filed, value));
        if entry.0 <= filed {
            *entry = (filed, value);
        }
    }
    latest
        .into_iter()
        .map(|((start, end), (_, value))| Fact { start, end, value })
        .collect()
}

/// Earlier tags win on the dates where several report.
fn merge(gaap: &Value, tags: &[&str], unit: &str, one: impl Fn(&[Fact]) -> Series) -> Series {
    let mut merged = Series::new();
    for tag in tags {
        for (end, value) in one(&facts(gaap, tag, unit)) {
            merged.entry(end).or_insert(value);
        }
    }
    merged
}

fn windows(facts: &[Fact], length: std::ops::RangeInclusive<i64>) -> Series {
    facts
        .iter()
        .filter(|fact| fact.days().is_some_and(|days| length.contains(&days)))
        .map(|fact| (fact.end.to_string(), fact.value))
        .collect()
}

/// Closing dates of fiscal years. A quarterly report can also carry a twelve
/// month window (Amazon's does), which is not a year of its own.
fn fiscal_year_ends(gaap: &Value) -> BTreeSet<String> {
    REVENUE
        .iter()
        .chain(NET_INCOME)
        .flat_map(|tag| gaap[tag]["units"]["USD"].as_array().into_iter().flatten())
        .filter(|fact| {
            !fact["form"]
                .as_str()
                .unwrap_or_default()
                .starts_with("10-Q")
        })
        .filter_map(|fact| {
            let date = |key: &str| fact[key].as_str()?.parse::<NaiveDate>().ok();
            let (start, end) = (date("start")?, date("end")?);
            ANNUAL_DAYS
                .contains(&(end - start).num_days())
                .then(|| end.to_string())
        })
        .collect()
}

/// Filers often give cash flow only year to date, and never the fourth quarter:
/// those quarters are the difference between two cumulative values.
fn quarters(facts: &[Fact], derive: bool) -> Series {
    let mut found = windows(facts, QUARTER_DAYS);
    if !derive {
        return found;
    }
    for fact in facts {
        let Some(start) = fact.start else { continue };
        let previous = facts.iter().find(|other| {
            other.start == Some(start) && QUARTER_DAYS.contains(&(fact.end - other.end).num_days())
        });
        if let Some(previous) = previous {
            found
                .entry(fact.end.to_string())
                .or_insert(fact.value - previous.value);
        }
    }
    found
}

/// The twelve months to `end`: the last full year, plus this year so far, minus
/// the same stretch of the year before.
fn trailing(
    gaap: &Value,
    tags: &[&str],
    unit: &str,
    year_end: NaiveDate,
    end: NaiveDate,
) -> Option<f64> {
    tags.iter().find_map(|tag| {
        let facts = facts(gaap, tag, unit);
        let longest = |matches: &dyn Fn(&Fact) -> bool| {
            facts
                .iter()
                .filter(|fact| fact.days().is_some_and(|days| YTD_DAYS.contains(&days)))
                .filter(|fact| matches(fact))
                .max_by_key(|fact| fact.days())
        };
        let year = facts.iter().find(|fact| {
            fact.end == year_end && fact.days().is_some_and(|days| ANNUAL_DAYS.contains(&days))
        })?;
        let current = longest(&|fact| fact.end == end)?;
        let previous = longest(&|fact| {
            (355..=375).contains(&(end - fact.end).num_days())
                && (fact.days().unwrap_or_default() - current.days().unwrap_or_default()).abs()
                    <= 10
        })?;
        Some(year.value + current.value - previous.value)
    })
}

struct Balances {
    assets: Series,
    liabilities: Series,
    equity: Series,
    cash: Series,
    short_investments: Series,
    long_debt: Series,
    total_long_debt: Series,
    debt_current: Series,
    long_debt_current: Series,
    short_borrowings: Series,
}

impl Balances {
    fn read(gaap: &Value) -> Self {
        // Balance sheet facts are a single date, with no start.
        let balance = |tags: &[&str]| {
            merge(gaap, tags, "USD", |facts| {
                facts
                    .iter()
                    .filter(|fact| fact.start.is_none())
                    .map(|fact| (fact.end.to_string(), fact.value))
                    .collect()
            })
        };
        Self {
            assets: balance(&["Assets"]),
            liabilities: balance(&["Liabilities"]),
            equity: balance(EQUITY),
            cash: balance(CASH),
            short_investments: balance(SHORT_INVESTMENTS),
            long_debt: balance(LONG_DEBT),
            total_long_debt: balance(TOTAL_LONG_DEBT),
            debt_current: balance(DEBT_CURRENT),
            long_debt_current: balance(LONG_DEBT_CURRENT),
            short_borrowings: balance(SHORT_BORROWINGS),
        }
    }

    /// `None` when no debt line is reported: a missed tag must not read as
    /// a company without debt.
    fn debt(&self, end: &str) -> Option<f64> {
        let at = |series: &Series| series.get(end).copied();
        let short = at(&self.short_borrowings);
        let current = at(&self.debt_current).or_else(|| {
            let parts = [at(&self.long_debt_current), short];
            parts
                .iter()
                .any(Option::is_some)
                .then(|| parts.iter().flatten().sum())
        });
        if let Some(long) = at(&self.long_debt) {
            return Some(long + current.unwrap_or_default());
        }
        match at(&self.total_long_debt) {
            Some(total) => Some(total + short.unwrap_or_default()),
            None => current,
        }
    }

    fn fill(&self, period: &mut Period) {
        let end = period.end.as_str();
        period.assets = self.assets.get(end).copied();
        period.liabilities = self.liabilities.get(end).copied();
        period.equity = self.equity.get(end).copied();
        period.cash = self
            .cash
            .get(end)
            .map(|cash| cash + self.short_investments.get(end).copied().unwrap_or_default());
        period.debt = self.debt(end);
    }
}

fn periods(
    balances: &Balances,
    flow: impl Fn(&[&str], &str) -> Series,
    kept: usize,
) -> Vec<Period> {
    let revenue = flow(REVENUE, "USD");
    let operating_income = flow(OPERATING_INCOME, "USD");
    let net_income = flow(NET_INCOME, "USD");
    let eps = flow(EPS, "USD/shares");
    let cash_flow = flow(CASH_FLOW, "USD");
    let depreciation = flow(DEPRECIATION, "USD");
    let financial_result = flow(FINANCIAL_RESULT, "USD");
    let income_taxes = flow(INCOME_TAXES, "USD");
    let discontinued = flow(DISCONTINUED, "USD");
    let dividends = flow(DIVIDENDS_PER_SHARE, "USD/shares");

    // A period exists where the income statement does.
    let ends: BTreeSet<&String> = revenue.keys().chain(net_income.keys()).collect();
    ends.into_iter()
        .rev()
        .take(kept)
        .map(|end| {
            let mut period = Period {
                end: end.clone(),
                revenue: revenue.get(end).copied(),
                operating_income: operating_income.get(end).copied(),
                net_income: net_income.get(end).copied(),
                eps_diluted: eps.get(end).copied(),
                operating_cash_flow: cash_flow.get(end).copied(),
                depreciation: depreciation.get(end).copied(),
                financial_result: financial_result.get(end).copied(),
                income_taxes: income_taxes.get(end).copied(),
                discontinued: discontinued.get(end).copied(),
                dividends_per_share: dividends.get(end).copied(),
                ..Period::default()
            };
            balances.fill(&mut period);
            period
        })
        .collect()
}

/// The last twelve months, when a quarter closed after the last full year.
fn last_twelve_months(gaap: &Value, balances: &Balances, year_end: &str) -> Option<Period> {
    let year_end = year_end.parse::<NaiveDate>().ok()?;
    let end = REVENUE
        .iter()
        .chain(NET_INCOME)
        .flat_map(|tag| facts(gaap, tag, "USD"))
        .filter(|fact| fact.end > year_end)
        .filter(|fact| fact.days().is_some_and(|days| YTD_DAYS.contains(&days)))
        .map(|fact| fact.end)
        .max()?;
    let flow = |tags: &[&str], unit: &str| trailing(gaap, tags, unit, year_end, end);
    let mut period = Period {
        end: end.to_string(),
        revenue: flow(REVENUE, "USD"),
        operating_income: flow(OPERATING_INCOME, "USD"),
        net_income: flow(NET_INCOME, "USD"),
        eps_diluted: flow(EPS, "USD/shares"),
        operating_cash_flow: flow(CASH_FLOW, "USD"),
        depreciation: flow(DEPRECIATION, "USD"),
        financial_result: flow(FINANCIAL_RESULT, "USD"),
        income_taxes: flow(INCOME_TAXES, "USD"),
        discontinued: flow(DISCONTINUED, "USD"),
        dividends_per_share: flow(DIVIDENDS_PER_SHARE, "USD/shares"),
        ..Period::default()
    };
    balances.fill(&mut period);
    (period.revenue.is_some() || period.net_income.is_some()).then_some(period)
}

/// `None` when the filer reports nothing in US GAAP dollars.
pub fn parse_company_facts(json: &Value) -> Option<Fundamentals> {
    let gaap = &json["facts"]["us-gaap"];
    let balances = Balances::read(gaap);
    let year_ends = fiscal_year_ends(gaap);
    let annual = periods(
        &balances,
        |tags, unit| {
            let mut series = merge(gaap, tags, unit, |facts| windows(facts, ANNUAL_DAYS));
            series.retain(|end, _| year_ends.contains(end));
            series
        },
        YEARS_KEPT,
    );
    let quarterly = periods(
        &balances,
        // Per-share amounts do not subtract exactly, so they are not derived.
        |tags, unit| merge(gaap, tags, unit, |facts| quarters(facts, unit == "USD")),
        QUARTERS_KEPT,
    );
    if annual.is_empty() && quarterly.is_empty() {
        return None;
    }
    let trailing = annual
        .first()
        .and_then(|year| last_twelve_months(gaap, &balances, &year.end));
    let shares = merge(
        &json["facts"]["dei"],
        &["EntityCommonStockSharesOutstanding"],
        "shares",
        |facts| {
            facts
                .iter()
                .map(|fact| (fact.end.to_string(), fact.value))
                .collect()
        },
    );
    Some(Fundamentals {
        company: json["entityName"].as_str().unwrap_or_default().to_string(),
        currency: "USD".to_string(),
        annual,
        quarterly,
        trailing,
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
        // The second quarter is the year to date minus the first.
        let quarterly: Vec<_> = result.quarterly.iter().map(|p| p.revenue).collect();
        assert_eq!(quarterly, [Some(40.0), Some(30.0)]);
        assert_eq!(result.shares_outstanding, Some(10.0));
    }

    #[test]
    fn adds_up_the_last_twelve_months_and_the_debt() {
        let instant = |val: f64| json!({ "end": "2025-06-30", "val": val, "filed": "2025-08-01" });
        let facts = json!({ "facts": { "us-gaap": {
            "Revenues": { "units": { "USD": [
                fact("2024-01-01", "2024-12-31", 100.0, "2025-02-01"),
                fact("2024-01-01", "2024-06-30", 40.0, "2024-08-01"),
                fact("2025-01-01", "2025-06-30", 70.0, "2025-08-01"),
            ] } },
            "LongTermDebtNoncurrent": { "units": { "USD": [instant(50.0)] } },
            "LongTermDebtCurrent": { "units": { "USD": [instant(5.0)] } },
            "CommercialPaper": { "units": { "USD": [instant(3.0)] } },
            "CashAndCashEquivalentsAtCarryingValue": { "units": { "USD": [instant(20.0)] } },
            "MarketableSecuritiesCurrent": { "units": { "USD": [instant(2.0)] } }
        } } });

        let trailing = parse_company_facts(&facts).unwrap().trailing.unwrap();

        assert_eq!(trailing.end, "2025-06-30");
        assert_eq!(trailing.revenue, Some(130.0));
        assert_eq!(trailing.debt, Some(58.0));
        assert_eq!(trailing.cash, Some(22.0));
        assert_eq!(trailing.equity, None);
    }

    #[test]
    fn a_twelve_month_window_in_a_quarterly_report_is_not_a_year() {
        let from = |start: &str, end: &str, val: f64, form: &str| json!({ "start": start, "end": end, "val": val, "filed": end, "form": form });
        let facts = json!({ "facts": { "us-gaap": {
            "NetIncomeLoss": { "units": { "USD": [
                from("2024-01-01", "2024-12-31", 10.0, "10-K"),
                from("2024-07-01", "2025-06-30", 12.0, "10-Q"),
            ] } }
        } } });

        let annual = parse_company_facts(&facts).unwrap().annual;

        let ends: Vec<_> = annual.iter().map(|p| p.end.as_str()).collect();
        assert_eq!(ends, ["2024-12-31"]);
    }

    #[test]
    fn depreciation_alone_stands_in_where_no_combined_figure_is_filed() {
        let year = |year: i32, val: f64| {
            fact(
                &format!("{year}-01-01"),
                &format!("{year}-12-31"),
                val,
                "2026-02-01",
            )
        };
        let facts = json!({ "facts": { "us-gaap": {
            "Revenues": { "units": { "USD": [year(2024, 90.0), year(2025, 100.0)] } },
            "DepreciationAndAmortization": { "units": { "USD": [year(2024, 8.0)] } },
            "Depreciation": { "units": { "USD": [year(2024, 6.0), year(2025, 7.0)] } }
        } } });

        let annual = parse_company_facts(&facts).unwrap().annual;

        let values: Vec<_> = annual.iter().map(|p| p.depreciation).collect();
        // The combined figure wins where there is one.
        assert_eq!(values, [Some(7.0), Some(8.0)]);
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
