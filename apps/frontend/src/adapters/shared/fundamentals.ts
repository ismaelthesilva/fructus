import { invoke } from "./platform";

export interface FundamentalsPeriod {
  end: string;
  revenue: number | null;
  operatingIncome: number | null;
  netIncome: number | null;
  epsDiluted: number | null;
  operatingCashFlow: number | null;
  assets: number | null;
  liabilities: number | null;
  equity: number | null;
  depreciation: number | null;
  financialResult: number | null;
  incomeTaxes: number | null;
  discontinued: number | null;
  /** Cash and short-term investments. */
  cash: number | null;
  debt: number | null;
  dividendsPerShare: number | null;
}

export interface Fundamentals {
  company: string;
  /** Currency the statements are reported in. */
  currency: string;
  /** Newest first. */
  annual: FundamentalsPeriod[];
  quarterly: FundamentalsPeriod[];
  /** The last twelve months, when newer than the last full year. */
  trailing: FundamentalsPeriod | null;
  sharesOutstanding: number | null;
}

export interface FundamentalsLookup {
  /** Whether a contact for the SEC is set; without one nothing is requested. */
  configured: boolean;
  /** Null when there are no filings for the symbol. */
  fundamentals: Fundamentals | null;
}

/** Company filings: SEC EDGAR for US listings, CVM for B3 (`BVMF`). */
export const getFundamentals = (symbol: string, exchangeMic?: string) =>
  invoke<FundamentalsLookup>("get_fundamentals", { symbol, exchangeMic });
