import type { Fundamentals, FundamentalsPeriod } from "@/adapters";

/** A ratio with a missing or zero base has no meaning. */
export function ratio(value: number | null, base: number | null): number | null {
  return value == null || !base ? null : value / base;
}

const sum = (a: number | null, b: number | null, sign = 1) =>
  a == null || b == null ? null : a + sign * b;

/** The columns of the table that come from others. */
export function derivedOf(period: FundamentalsPeriod) {
  const ebitda = sum(period.operatingIncome, period.depreciation);
  const netDebt = sum(period.debt, period.cash, -1);
  const equity = period.equity != null && period.equity > 0 ? period.equity : null;
  return {
    ebitda,
    ebitdaMargin: ratio(ebitda, period.revenue),
    netMargin: ratio(period.netIncome, period.revenue),
    // Returns on a negative equity would read backwards.
    returnOnEquity: ratio(period.netIncome, equity),
    netDebt,
    netDebtToEbitda: ebitda != null && ebitda > 0 ? ratio(netDebt, ebitda) : null,
  };
}

/** The newest twelve months known: the trailing sum, or the last full year. */
export function latestOf(fundamentals: Fundamentals): FundamentalsPeriod | undefined {
  return fundamentals.trailing ?? fundamentals.annual[0];
}

/** Change between the first and last of a series, and the yearly rate behind it. */
export function growthOf(first: number | null, last: number | null, years: number) {
  if (first == null || last == null || first <= 0 || years <= 0) return null;
  return {
    gain: last - first,
    change: last / first - 1,
    // A yearly rate between a profit and a loss is undefined.
    yearly: last > 0 ? (last / first) ** (1 / years) - 1 : null,
  };
}

/** Multiples of the latest price over the latest twelve months, in US dollars. */
export function valuationOf(fundamentals: Fundamentals, price: number) {
  const latest = latestOf(fundamentals);
  const shares = fundamentals.sharesOutstanding;
  const marketCap = shares && price > 0 ? shares * price : null;
  const positive = (value: number | null | undefined) => (value && value > 0 ? value : null);
  return {
    marketCap,
    priceToEarnings: price > 0 ? ratio(price, positive(latest?.epsDiluted)) : null,
    priceToSales: ratio(marketCap, positive(latest?.revenue)),
    priceToBook: ratio(marketCap, positive(latest?.equity)),
  };
}
