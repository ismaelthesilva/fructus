//! Brazilian company statements from the CVM open data portal.
//!
//! The CVM publishes one archive a year with every listed company. They are
//! downloaded when the user asks, kept in a cache directory and read for one
//! company at a time. Nothing about the user is sent: the files are the same for
//! everyone.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Datelike;
use tokio::sync::Mutex;

use super::{unavailable, Fundamentals, Period};
use crate::errors::{Error, Result};

const BASE_URL: &str = "https://dados.cvm.gov.br/dados/CIA_ABERTA/DOC";
const YEARS: i32 = 6;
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
    let (registry, archives) = {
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
        let mut archives = Vec::new();
        for year in (this_year - YEARS..=this_year).rev() {
            if let Some(path) = cached(&directory, "DFP", "dfp", year).await? {
                archives.push((year, path));
            }
        }
        (registry.ok_or_else(unavailable)?, archives)
    };

    let symbol = symbol.to_string();
    tokio::task::spawn_blocking(move || read_company(&symbol, &registry, &archives))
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

fn read_company(
    symbol: &str,
    registry: &Path,
    archives: &[(i32, PathBuf)],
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
    let mut periods: BTreeMap<String, Period> = BTreeMap::new();
    // Newest first: a later filing restates the year before.
    for (year, archive) in archives {
        let statement = |name: &str, scope: &str| {
            rows(
                archive,
                &format!("dfp_cia_aberta_{name}_{scope}_{year}.csv"),
                Some(&number),
            )
        };
        // Consolidated figures when the company has subsidiaries.
        let mut scope = "con";
        let mut income = statement("DRE", scope)?;
        if income.is_empty() {
            scope = "ind";
            income = statement("DRE", scope)?;
        }
        if let Some(row) = income.first() {
            if company.is_empty() {
                company = field(row, "DENOM_CIA").to_string();
            }
        }
        let tables = Tables {
            income,
            assets: statement("BPA", scope)?,
            liabilities: statement("BPP", scope)?,
            added_value: statement("DVA", scope)?,
            cash_flow: statement("DFC_MI", scope)?,
        };
        for (end, period) in periods_of(&tables) {
            periods.entry(end).or_insert(period);
        }
    }
    if periods.is_empty() {
        return Ok(None);
    }
    Ok(Some(Fundamentals {
        company,
        currency: "BRL".to_string(),
        annual: periods.into_values().rev().collect(),
        quarterly: Vec::new(),
        trailing: None,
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

    fn statement(lines: &[(&str, &str, &str, f64)]) -> String {
        let mut text = String::from(
            "CNPJ_CIA;VERSAO;DENOM_CIA;ESCALA_MOEDA;DT_FIM_EXERC;CD_CONTA;DS_CONTA;VL_CONTA\r\n",
        );
        for (end, code, name, value) in lines {
            text += &format!("{CNPJ};1;ACME S.A.;MIL;{end};{code};{name};{value}\r\n");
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

        let result = read_company("ACME3", &registry, &archives)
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
        assert!(read_company("NONE3", &registry, &archives)
            .unwrap()
            .is_none());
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
        }
    }
}
