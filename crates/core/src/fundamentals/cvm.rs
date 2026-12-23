//! Brazilian company statements from the CVM open data portal.
//!
//! The CVM publishes, for each year, an archive of annual statements (DFP) and
//! one of quarterly statements (ITR) with every listed company. They are
//! downloaded when the user asks, kept in a cache directory and read for one
//! company at a time. Nothing about the user is sent: the files are the same for
//! everyone.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::{Datelike, NaiveDate};
use tokio::sync::Mutex;

use super::{unavailable, Fundamentals, Period};
use crate::errors::{Error, Result};

const BASE_URL: &str = "https://dados.cvm.gov.br/dados/CIA_ABERTA/DOC";
const YEARS: i32 = 6;
/// Quarterly archives are large: this year and the one before are enough for
/// the last twelve months.
const INTERIM_YEARS: i32 = 1;
const QUARTERS_KEPT: usize = 12;
const QUARTER_DAYS: std::ops::RangeInclusive<i64> = 80..=100;
/// Companies restate and file late, so a cached archive is fetched again.
const CACHE_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const TIMEOUT: Duration = Duration::from_secs(180);
const MAX_ARCHIVE_BYTES: usize = 100 * 1024 * 1024;

/// One download at a time: two requests must not write the same file.
static DOWNLOADS: Mutex<()> = Mutex::const_new(());

/// `None` when no listed company trades under this code.
pub(super) async fn company(symbol: &str, cache_dir: &Path) -> Result<Option<Fundamentals>> {
    let directory = cache_dir.join("cvm");
    let this_year = chrono::Utc::now().year();
    let (registry, annual, interim) = {
        let _guard = DOWNLOADS.lock().await;
        std::fs::create_dir_all(&directory).map_err(|_| unavailable())?;
        // The registry of the new year appears some weeks into it.
        let mut registry = None;
        for year in [this_year, this_year - 1] {
            registry = cached(&directory, "FCA", "fca", year).await?;
            if registry.is_some() {
                break;
            }
        }
        let mut annual = Vec::new();
        for year in (this_year - YEARS..=this_year).rev() {
            if let Some(path) = cached(&directory, "DFP", "dfp", year).await? {
                annual.push((year, path));
            }
        }
        let mut interim = Vec::new();
        for year in (this_year - INTERIM_YEARS..=this_year).rev() {
            if let Some(path) = cached(&directory, "ITR", "itr", year).await? {
                interim.push((year, path));
            }
        }
        (registry.ok_or_else(unavailable)?, annual, interim)
    };

    let symbol = symbol.to_string();
    tokio::task::spawn_blocking(move || read_company(&symbol, &registry, &annual, &interim))
        .await
        .map_err(|_| unavailable())?
}

/// The archive on disk, downloading it when missing or old. `None` when the CVM
/// has not published that year.
async fn cached(directory: &Path, folder: &str, kind: &str, year: i32) -> Result<Option<PathBuf>> {
    let name = format!("{kind}_cia_aberta_{year}.zip");
    let path = directory.join(&name);
    let age = std::fs::metadata(&path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok());
    if age.is_some_and(|age| age < CACHE_AGE) {
        return Ok(Some(path));
    }
    let stale = age.is_some().then(|| path.clone());
    let response = wealthfolio_http::client()
        .get(format!("{BASE_URL}/{folder}/DADOS/{name}"))
        .timeout(TIMEOUT)
        .send()
        .await;
    let response = match response {
        Ok(response) if response.status() == reqwest::StatusCode::NOT_FOUND => return Ok(stale),
        Ok(response) if response.status().is_success() => response,
        // An old copy is better than none when the portal is down.
        _ => return stale.map(Some).ok_or_else(unavailable),
    };
    let body = match response.bytes().await {
        Ok(body) if body.len() <= MAX_ARCHIVE_BYTES => body,
        _ => return stale.map(Some).ok_or_else(unavailable),
    };
    let partial = directory.join(format!("{name}.part"));
    std::fs::write(&partial, &body)
        .and_then(|()| std::fs::rename(&partial, &path))
        .map_err(|_| unavailable())?;
    Ok(Some(path))
}

type Row = HashMap<String, String>;

/// The rows of one table whose first column passes `keep`. The files are Latin-1,
/// semicolon separated and unquoted, with the company number first, so other
/// companies are skipped without being decoded.
fn rows(archive: &Path, table: &str, keep: Option<&str>) -> Result<Vec<Row>> {
    let broken = |_| Error::Unexpected("Unreadable CVM archive".to_string());
    let mut zip = zip::ZipArchive::new(File::open(archive).map_err(|_| unavailable())?)
        .map_err(|_| Error::Unexpected("Unreadable CVM archive".to_string()))?;
    let entry = match zip.by_name(table) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(Vec::new()),
        Err(_) => return Err(Error::Unexpected("Unreadable CVM archive".to_string())),
    };
    let mut reader = BufReader::new(entry);
    let decode = |bytes: &[u8]| -> Vec<String> {
        bytes
            .iter()
            .map(|&byte| byte as char)
            .collect::<String>()
            .trim_end_matches(['\r', '\n'])
            .split(';')
            .map(str::to_string)
            .collect()
    };
    let mut line = Vec::new();
    reader.read_until(b'\n', &mut line).map_err(broken)?;
    let header = decode(&line);
    let mut found = Vec::new();
    loop {
        line.clear();
        if reader.read_until(b'\n', &mut line).map_err(broken)? == 0 {
            return Ok(found);
        }
        if keep.is_none_or(|prefix| line.starts_with(prefix.as_bytes())) {
            found.push(header.iter().cloned().zip(decode(&line)).collect());
        }
    }
}

fn field<'a>(row: &'a Row, name: &str) -> &'a str {
    row.get(name).map(String::as_str).unwrap_or_default()
}

/// The company number behind a trading code, preferring a listing still active.
fn company_number(listings: &[Row], symbol: &str) -> Option<(String, bool)> {
    listings
        .iter()
        .filter(|row| field(row, "Codigo_Negociacao").trim() == symbol)
        .max_by_key(|row| field(row, "Data_Fim_Negociacao").is_empty())
        .map(|row| {
            (
                field(row, "CNPJ_Companhia").to_string(),
                field(row, "Data_Fim_Negociacao").is_empty(),
            )
        })
}

/// Figures accumulated from the start of a fiscal year, by (start, end).
type Spans = BTreeMap<(NaiveDate, NaiveDate), Period>;

/// One company's statements in one archive.
struct Filing {
    company: String,
    periods: Vec<(Option<NaiveDate>, Period)>,
}

fn date(text: &str) -> Option<NaiveDate> {
    text.parse().ok()
}

/// Quarterly reports give both the quarter and the year so far: keep the latter,
/// which is the only form cash flow and added value come in.
fn year_to_date(mut rows: Vec<Row>) -> Vec<Row> {
    let mut starts: HashMap<String, String> = HashMap::new();
    for row in &rows {
        let start = field(row, "DT_INI_EXERC");
        let earliest = starts
            .entry(field(row, "DT_FIM_EXERC").to_string())
            .or_insert_with(|| start.to_string());
        if start < earliest.as_str() {
            *earliest = start.to_string();
        }
    }
    rows.retain(|row| {
        starts
            .get(field(row, "DT_FIM_EXERC"))
            .is_some_and(|start| start == field(row, "DT_INI_EXERC"))
    });
    rows
}

fn read_filing(archive: &Path, kind: &str, year: i32, number: &str) -> Result<Filing> {
    let statement = |name: &str, scope: &str| {
        rows(
            archive,
            &format!("{kind}_cia_aberta_{name}_{scope}_{year}.csv"),
            Some(number),
        )
        .map(year_to_date)
    };
    // Consolidated figures when the company has subsidiaries.
    let mut scope = "con";
    let mut income = statement("DRE", scope)?;
    if income.is_empty() {
        scope = "ind";
        income = statement("DRE", scope)?;
    }
    let company = income
        .first()
        .map(|row| field(row, "DENOM_CIA").to_string())
        .unwrap_or_default();
    let starts: HashMap<String, NaiveDate> = income
        .iter()
        .filter_map(|row| {
            Some((
                field(row, "DT_FIM_EXERC").to_string(),
                date(field(row, "DT_INI_EXERC"))?,
            ))
        })
        .collect();
    let tables = Tables {
        income,
        assets: statement("BPA", scope)?,
        liabilities: statement("BPP", scope)?,
        added_value: statement("DVA", scope)?,
        cash_flow: statement("DFC_MI", scope)?,
    };
    Ok(Filing {
        company,
        periods: periods_of(&tables)
            .into_iter()
            .map(|(end, period)| (starts.get(&end).copied(), period))
            .collect(),
    })
}

/// Adds what an older filing knows and the newer one left out, such as the
/// balance sheet of a quarter that later appears only as a comparison.
fn fill_from(period: &mut Period, older: &Period) {
    let fill = |value: &mut Option<f64>, other: Option<f64>| *value = value.or(other);
    fill(&mut period.revenue, older.revenue);
    fill(&mut period.operating_income, older.operating_income);
    fill(&mut period.net_income, older.net_income);
    fill(&mut period.operating_cash_flow, older.operating_cash_flow);
    fill(&mut period.depreciation, older.depreciation);
    fill(&mut period.financial_result, older.financial_result);
    fill(&mut period.income_taxes, older.income_taxes);
    fill(&mut period.discontinued, older.discontinued);
    fill(&mut period.assets, older.assets);
    fill(&mut period.liabilities, older.liabilities);
    fill(&mut period.equity, older.equity);
    fill(&mut period.cash, older.cash);
    fill(&mut period.debt, older.debt);
}

/// `base` with its flows combined with another period's; balances are kept.
fn with_flows(
    base: &Period,
    other: &Period,
    combine: impl Fn(Option<f64>, Option<f64>) -> Option<f64>,
) -> Period {
    Period {
        revenue: combine(base.revenue, other.revenue),
        operating_income: combine(base.operating_income, other.operating_income),
        net_income: combine(base.net_income, other.net_income),
        operating_cash_flow: combine(base.operating_cash_flow, other.operating_cash_flow),
        depreciation: combine(base.depreciation, other.depreciation),
        financial_result: combine(base.financial_result, other.financial_result),
        income_taxes: combine(base.income_taxes, other.income_taxes),
        discontinued: combine(base.discontinued, other.discontinued),
        ..base.clone()
    }
}

fn difference(current: Option<f64>, previous: Option<f64>) -> Option<f64> {
    Some(current? - previous?)
}

/// Newest first. A quarter is what its year had accumulated less what it had a
/// quarter before; the fourth comes from the annual statement.
fn quarters(spans: &Spans) -> Vec<Period> {
    let mut found: Vec<Period> = spans
        .iter()
        // Comparison columns have no balance sheet of their own.
        .filter(|(_, period)| period.assets.is_some())
        .filter_map(|(&(start, end), period)| {
            if (end - start).num_days() <= *QUARTER_DAYS.end() {
                return Some(period.clone());
            }
            let (_, previous) = spans.iter().find(|((other_start, other_end), _)| {
                *other_start == start && QUARTER_DAYS.contains(&(end - *other_end).num_days())
            })?;
            Some(with_flows(period, previous, difference))
        })
        .collect();
    found.sort_by(|a, b| b.end.cmp(&a.end));
    found.truncate(QUARTERS_KEPT);
    found
}

/// The twelve months to the latest quarter closed after the last full year: that
/// year, plus this year so far, less the same stretch a year before.
fn last_twelve_months(spans: &Spans, year: &Period) -> Option<Period> {
    let year_end = date(&year.end)?;
    let (&(start, end), current) = spans
        .iter()
        .filter(|((_, end), period)| *end > year_end && period.assets.is_some())
        .max_by_key(|((_, end), _)| *end)?;
    let (_, previous) = spans.iter().find(|((other_start, other_end), _)| {
        (355..=375).contains(&(end - *other_end).num_days())
            && ((*other_end - *other_start).num_days() - (end - start).num_days()).abs() <= 10
    })?;
    let so_far = with_flows(current, previous, difference);
    Some(with_flows(&so_far, year, |part, full| Some(part? + full?)))
}

fn read_company(
    symbol: &str,
    registry: &Path,
    annual_archives: &[(i32, PathBuf)],
    interim_archives: &[(i32, PathBuf)],
) -> Result<Option<Fundamentals>> {
    let table = registry
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.rsplit('_').next())
        .map(|year| format!("fca_cia_aberta_valor_mobiliario_{year}.csv"))
        .ok_or_else(unavailable)?;
    let Some((number, _)) = company_number(&rows(registry, &table, None)?, symbol) else {
        return Ok(None);
    };

    let mut company = String::new();
    let mut annual: BTreeMap<String, Period> = BTreeMap::new();
    let mut spans = Spans::new();
    // Newest first: a later filing restates the year before.
    let archives = interim_archives
        .iter()
        .map(|archive| ("itr", archive))
        .chain(annual_archives.iter().map(|archive| ("dfp", archive)));
    for (kind, (year, archive)) in archives {
        let filing = read_filing(archive, kind, *year, &number)?;
        if company.is_empty() || kind == "dfp" && !filing.company.is_empty() {
            company = filing.company;
        }
        for (start, period) in filing.periods {
            if kind == "dfp" {
                annual
                    .entry(period.end.clone())
                    .or_insert_with(|| period.clone());
            }
            let (Some(start), Some(end)) = (start, date(&period.end)) else {
                continue;
            };
            spans
                .entry((start, end))
                .and_modify(|newer| fill_from(newer, &period))
                .or_insert(period);
        }
    }
    let annual: Vec<Period> = annual.into_values().rev().collect();
    let Some(latest) = annual.first() else {
        return Ok(None);
    };
    Ok(Some(Fundamentals {
        company,
        currency: "BRL".to_string(),
        trailing: last_twelve_months(&spans, latest),
        quarterly: quarters(&spans),
        annual,
        // Share counts in these files mix units and thousands.
        shares_outstanding: None,
    }))
}

struct Tables {
    income: Vec<Row>,
    assets: Vec<Row>,
    liabilities: Vec<Row>,
    added_value: Vec<Row>,
    cash_flow: Vec<Row>,
}

/// One line of a statement by closing date, keeping the latest version filed.
fn line(rows: &[Row], matches: impl Fn(&str, &str) -> bool) -> BTreeMap<String, f64> {
    let mut found: BTreeMap<String, (u32, f64)> = BTreeMap::new();
    for row in rows {
        if !matches(field(row, "CD_CONTA"), field(row, "DS_CONTA")) {
            continue;
        }
        let Ok(value) = field(row, "VL_CONTA").parse::<f64>() else {
            continue;
        };
        let scale = if field(row, "ESCALA_MOEDA") == "MIL" {
            1000.0
        } else {
            1.0
        };
        let version = field(row, "VERSAO").parse().unwrap_or(0);
        let entry = found
            .entry(field(row, "DT_FIM_EXERC").to_string())
            .or_insert((version, value * scale));
        if version > entry.0 {
            *entry = (version, value * scale);
        }
    }
    found
        .into_iter()
        .map(|(end, (_, value))| (end, value))
        .collect()
}

/// Accounts directly under a statement, such as `3.05`.
fn top_level(code: &str) -> bool {
    code.matches('.').count() == 1
}

fn periods_of(tables: &Tables) -> BTreeMap<String, Period> {
    let income = &tables.income;
    let revenue = line(income, |code, _| code == "3.01");
    // Banks lay their statements out differently and have no EBITDA or net debt.
    let bank = income.iter().any(|row| {
        field(row, "CD_CONTA") == "3.01" && field(row, "DS_CONTA").contains("Intermedia")
    });
    let operating = line(income, |_, name| {
        name.starts_with("Resultado Antes do Resultado Financeiro")
    });
    let financial = line(income, |code, name| {
        top_level(code) && name == "Resultado Financeiro"
    });
    let taxes = line(income, |code, name| {
        top_level(code) && name.starts_with("Imposto de Renda")
    });
    let discontinued = line(income, |code, name| {
        top_level(code) && name.contains("Descontinuadas")
    });
    let net_income = line(income, |code, name| {
        top_level(code) && name.starts_with("Lucro") && name.ends_with("Período")
    });
    let assets = line(&tables.assets, |code, _| code == "1");
    let equity = line(&tables.liabilities, |code, name| {
        top_level(code) && name.starts_with("Patrimônio Líquido")
    });
    let current_liabilities = line(&tables.liabilities, |code, _| code == "2.01");
    let other_liabilities = line(&tables.liabilities, |code, _| code == "2.02");
    let debt_of = |wanted: &'static str| {
        line(&tables.liabilities, move |code, name| {
            code == wanted && name.starts_with("Empréstimos e Financiamentos")
        })
    };
    let (short_debt, long_debt) = (debt_of("2.01.04"), debt_of("2.02.01"));
    let cash = line(&tables.assets, |code, name| {
        code == "1.01.01" && name.starts_with("Caixa")
    });
    let investments = line(&tables.assets, |code, name| {
        code == "1.01.02" && name.starts_with("Aplicações")
    });
    let depreciation = line(&tables.added_value, |code, name| {
        code.starts_with("7.0") && name.starts_with("Depreciação")
    });
    let operating_cash = line(&tables.cash_flow, |code, _| code == "6.01");

    let ends: Vec<String> = revenue.keys().chain(net_income.keys()).cloned().collect();
    ends.into_iter()
        .map(|end| {
            let at = |series: &BTreeMap<String, f64>| series.get(&end).copied();
            let industrial = |value: Option<f64>| if bank { None } else { value };
            let debt = match (at(&short_debt), at(&long_debt)) {
                (None, None) => None,
                (short, long) => Some(short.unwrap_or_default() + long.unwrap_or_default()),
            };
            let period = Period {
                end: end.clone(),
                revenue: at(&revenue),
                operating_income: industrial(at(&operating)),
                net_income: at(&net_income),
                operating_cash_flow: at(&operating_cash),
                assets: at(&assets),
                // A bank numbers its liabilities differently.
                liabilities: industrial(
                    at(&current_liabilities)
                        .zip(at(&other_liabilities))
                        .map(|(current, other)| current + other),
                ),
                equity: at(&equity),
                // Both are reported as deductions.
                depreciation: industrial(at(&depreciation).map(f64::abs)),
                financial_result: industrial(at(&financial)),
                income_taxes: at(&taxes).map(|value| -value),
                discontinued: at(&discontinued),
                cash: industrial(at(&cash).map(|cash| cash + at(&investments).unwrap_or_default())),
                debt: industrial(debt),
                ..Period::default()
            };
            (end, period)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const CNPJ: &str = "00.000.000/0001-00";

    /// A Latin-1 archive like the CVM's, with the given tables.
    fn archive(directory: &Path, name: &str, tables: &[(&str, String)]) -> PathBuf {
        let path = directory.join(name);
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for (table, text) in tables {
            zip.start_file(*table, zip::write::SimpleFileOptions::default())
                .unwrap();
            let latin1: Vec<u8> = text.chars().map(|c| c as u8).collect();
            zip.write_all(&latin1).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    /// Flow lines of a quarterly report: (start, end, code, description, value).
    fn interim(lines: &[(&str, &str, &str, &str, f64)]) -> String {
        let mut text = String::from(
            "CNPJ_CIA;VERSAO;DENOM_CIA;ESCALA_MOEDA;DT_INI_EXERC;DT_FIM_EXERC;CD_CONTA;DS_CONTA;VL_CONTA\r\n",
        );
        for (start, end, code, name, value) in lines {
            text += &format!("{CNPJ};1;ACME S.A.;MIL;{start};{end};{code};{name};{value}\r\n");
        }
        text
    }

    fn statement(lines: &[(&str, &str, &str, f64)]) -> String {
        let mut text = String::from(
            "CNPJ_CIA;VERSAO;DENOM_CIA;ESCALA_MOEDA;DT_INI_EXERC;DT_FIM_EXERC;CD_CONTA;DS_CONTA;VL_CONTA\r\n",
        );
        for (end, code, name, value) in lines {
            // Balance sheets leave the start empty.
            let start = if code.starts_with(['1', '2']) {
                String::new()
            } else {
                format!("{}-01-01", &end[..4])
            };
            text += &format!("{CNPJ};1;ACME S.A.;MIL;{start};{end};{code};{name};{value}\r\n");
        }
        // Another company in the same file.
        text += "11.111.111/0001-11;1;OUTRA;MIL;2025-12-31;3.01;Receita;999\r\n";
        text
    }

    #[test]
    fn reads_one_company_and_prefers_the_newest_filing() {
        let directory = tempfile::tempdir().unwrap();
        let registry = archive(
            directory.path(),
            "fca_cia_aberta_2026.zip",
            &[(
                "fca_cia_aberta_valor_mobiliario_2026.csv",
                format!(
                    "CNPJ_Companhia;Codigo_Negociacao;Data_Fim_Negociacao\r\n{CNPJ};ACME3;\r\n"
                ),
            )],
        );
        let year = |year: i32, revenue_before: f64, revenue: f64| {
            let (end, before) = (format!("{year}-12-31"), format!("{}-12-31", year - 1));
            let income = statement(&[
                (&before, "3.01", "Receita de Venda", revenue_before),
                (&end, "3.01", "Receita de Venda", revenue),
                (
                    &end,
                    "3.05",
                    "Resultado Antes do Resultado Financeiro e dos Tributos",
                    30.0,
                ),
                (&end, "3.08", "Imposto de Renda e Contribuição Social", -5.0),
                (&end, "3.11", "Lucro/Prejuízo Consolidado do Período", 20.0),
            ]);
            let owed = statement(&[
                (&end, "2.01", "Passivo Circulante", 60.0),
                (&end, "2.02", "Passivo Não Circulante", 15.0),
                (&end, "2.01.04", "Empréstimos e Financiamentos", 40.0),
                (&end, "2.02.01", "Empréstimos e Financiamentos", 10.0),
                (&end, "2.03", "Patrimônio Líquido Consolidado", 100.0),
            ]);
            let added =
                statement(&[(&end, "7.04.01", "Depreciação, Amortização e Exaustão", -4.0)]);
            let path = archive(
                directory.path(),
                &format!("dfp_cia_aberta_{year}.zip"),
                &[
                    (&format!("dfp_cia_aberta_DRE_con_{year}.csv"), income),
                    (&format!("dfp_cia_aberta_BPP_con_{year}.csv"), owed),
                    (&format!("dfp_cia_aberta_DVA_con_{year}.csv"), added),
                ],
            );
            (year, path)
        };
        let archives = [year(2025, 210.0, 250.0), year(2024, 150.0, 200.0)];

        let result = read_company("ACME3", &registry, &archives, &[])
            .unwrap()
            .unwrap();

        assert_eq!(result.company, "ACME S.A.");
        let revenue: Vec<_> = result
            .annual
            .iter()
            .map(|p| (p.end.as_str(), p.revenue))
            .collect();
        assert_eq!(
            revenue,
            [
                ("2025-12-31", Some(250_000.0)),
                // Restated by the 2025 filing.
                ("2024-12-31", Some(210_000.0)),
                ("2023-12-31", Some(150_000.0)),
            ]
        );
        let latest = &result.annual[0];
        assert_eq!(latest.operating_income, Some(30_000.0));
        assert_eq!(latest.depreciation, Some(4_000.0));
        assert_eq!(latest.debt, Some(50_000.0));
        assert_eq!(latest.liabilities, Some(75_000.0));
        assert_eq!(latest.equity, Some(100_000.0));
        assert_eq!(latest.income_taxes, Some(5_000.0));
        assert!(read_company("NONE3", &registry, &archives, &[])
            .unwrap()
            .is_none());
    }

    #[test]
    fn derives_quarters_and_the_last_twelve_months() {
        let directory = tempfile::tempdir().unwrap();
        let registry = archive(
            directory.path(),
            "fca_cia_aberta_2026.zip",
            &[(
                "fca_cia_aberta_valor_mobiliario_2026.csv",
                format!(
                    "CNPJ_Companhia;Codigo_Negociacao;Data_Fim_Negociacao\r\n{CNPJ};ACME3;\r\n"
                ),
            )],
        );
        let revenue = "Receita de Venda";
        let dfp = archive(
            directory.path(),
            "dfp_cia_aberta_2025.zip",
            &[
                (
                    "dfp_cia_aberta_DRE_con_2025.csv",
                    statement(&[("2025-12-31", "3.01", revenue, 100.0)]),
                ),
                (
                    "dfp_cia_aberta_BPA_con_2025.csv",
                    statement(&[("2025-12-31", "1", "Ativo Total", 500.0)]),
                ),
            ],
        );
        let itr = |year: i32, lines: &[(&str, &str, &str, &str, f64)], assets: &[&str]| {
            let balances: Vec<_> = assets
                .iter()
                .map(|end| (*end, "1", "Ativo Total", 400.0))
                .collect();
            let path = archive(
                directory.path(),
                &format!("itr_cia_aberta_{year}.zip"),
                &[
                    (
                        &format!("itr_cia_aberta_DRE_con_{year}.csv"),
                        interim(lines),
                    ),
                    (
                        &format!("itr_cia_aberta_BPA_con_{year}.csv"),
                        statement(&balances),
                    ),
                ],
            );
            (year, path)
        };
        let this_year = itr(
            2026,
            &[
                ("2025-01-01", "2025-06-30", "3.01", revenue, 45.0),
                ("2026-01-01", "2026-03-31", "3.01", revenue, 30.0),
                ("2026-01-01", "2026-06-30", "3.01", revenue, 65.0),
                // The quarter alone, which the year-to-date line replaces.
                ("2026-04-01", "2026-06-30", "3.01", revenue, 35.0),
            ],
            &["2026-03-31", "2026-06-30"],
        );
        let last_year = itr(
            2025,
            &[
                ("2025-01-01", "2025-06-30", "3.01", revenue, 44.0),
                ("2025-01-01", "2025-09-30", "3.01", revenue, 70.0),
            ],
            &["2025-06-30", "2025-09-30"],
        );

        let result = read_company("ACME3", &registry, &[(2025, dfp)], &[this_year, last_year])
            .unwrap()
            .unwrap();

        let quarterly: Vec<_> = result
            .quarterly
            .iter()
            .map(|p| (p.end.as_str(), p.revenue))
            .collect();
        assert_eq!(
            quarterly,
            [
                ("2026-06-30", Some(35_000.0)),
                ("2026-03-31", Some(30_000.0)),
                ("2025-12-31", Some(30_000.0)),
                // Restated: 70 to September, less the 45 now reported to June.
                ("2025-09-30", Some(25_000.0)),
            ]
        );
        let trailing = result.trailing.unwrap();
        assert_eq!(trailing.end, "2026-06-30");
        // 100 for 2025, plus 65 this year, less 45 a year before.
        assert_eq!(trailing.revenue, Some(120_000.0));
        assert_eq!(trailing.assets, Some(400_000.0));
    }

    /// Reads real archives already on disk: set CVM_CACHE to a directory that
    /// holds `cvm/`, then run with `--ignored`.
    #[tokio::test]
    #[ignore = "uses real CVM files"]
    async fn live_companies() {
        let cache = PathBuf::from(std::env::var("CVM_CACHE").unwrap());
        for symbol in ["WEGE3", "ITUB4", "PETR4", "VALE3", "BBAS3", "HGLG11"] {
            let result = company(symbol, &cache).await.unwrap();
            println!("== {symbol} {:?}", result.as_ref().map(|r| &r.company));
            for p in result.iter().flat_map(|r| r.annual.iter().take(7)) {
                let millions = |v: Option<f64>| v.map(|v| (v / 1e6).round());
                println!(
                    "{} rev={:?} ebit={:?} da={:?} ni={:?} eq={:?} cash={:?} debt={:?}",
                    p.end,
                    millions(p.revenue),
                    millions(p.operating_income),
                    millions(p.depreciation),
                    millions(p.net_income),
                    millions(p.equity),
                    millions(p.cash),
                    millions(p.debt),
                );
            }
            for p in result
                .iter()
                .flat_map(|r| r.trailing.iter().chain(r.quarterly.iter()))
            {
                let millions = |v: Option<f64>| v.map(|v| (v / 1e6).round());
                println!(
                    "  q {} rev={:?} ebit={:?} da={:?} ni={:?} eq={:?}",
                    p.end,
                    millions(p.revenue),
                    millions(p.operating_income),
                    millions(p.depreciation),
                    millions(p.net_income),
                    millions(p.equity),
                );
            }
        }
    }
}
