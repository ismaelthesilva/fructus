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
}

export interface Fundamentals {
  company: string;
  /** Newest first. */
  annual: FundamentalsPeriod[];
  quarterly: FundamentalsPeriod[];
  sharesOutstanding: number | null;
}

export interface FundamentalsLookup {
  /** Whether a contact for the SEC is set; without one nothing is requested. */
  configured: boolean;
  /** Null when there are no filings for the symbol. */
  fundamentals: Fundamentals | null;
}

/** Company filings from SEC EDGAR. */
export const getFundamentals = (symbol: string) =>
  invoke<FundamentalsLookup>("get_fundamentals", { symbol });
