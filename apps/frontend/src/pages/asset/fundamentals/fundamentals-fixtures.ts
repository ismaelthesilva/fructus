import type { FundamentalsPeriod } from "@/adapters";

/** Test data: a period with nothing reported but what is given. */
export const periodFixture = (values: Partial<FundamentalsPeriod> = {}): FundamentalsPeriod => ({
  end: "2025-12-31",
  revenue: null,
  operatingIncome: null,
  netIncome: null,
  epsDiluted: null,
  operatingCashFlow: null,
  assets: null,
  liabilities: null,
  equity: null,
  depreciation: null,
  financialResult: null,
  incomeTaxes: null,
  discontinued: null,
  cash: null,
  debt: null,
  dividendsPerShare: null,
  ...values,
});
