import type { Fundamentals, FundamentalsPeriod } from "@/adapters";

/** A ratio with a missing or zero base has no meaning. */
export function ratio(value: number | null, base: number | null): number | null {
  return value == null || !base ? null : value / base;
}

export function indicatorsOf(period: FundamentalsPeriod, previous: FundamentalsPeriod | undefined) {
  const growth = ratio(period.revenue, previous?.revenue ?? null);
  return {
    revenueGrowth: growth == null ? null : growth - 1,
    operatingMargin: ratio(period.operatingIncome, period.revenue),
    netMargin: ratio(period.netIncome, period.revenue),
    // Returns on a negative equity would read backwards.
    returnOnEquity:
      period.equity && period.equity > 0
        ? period.netIncome == null
          ? null
          : period.netIncome / period.equity
        : null,
    liabilitiesToEquity:
      period.equity && period.equity > 0 ? ratio(period.liabilities, period.equity) : null,
  };
}

/** Multiples of the latest price over the latest fiscal year, in US dollars. */
export function valuationOf(fundamentals: Fundamentals, price: number) {
  const year = fundamentals.annual[0];
  const shares = fundamentals.sharesOutstanding;
  const marketCap = shares && price > 0 ? shares * price : null;
  const positive = (value: number | null | undefined) => (value && value > 0 ? value : null);
  return {
    marketCap,
    priceToEarnings: price > 0 ? ratio(price, positive(year?.epsDiluted)) : null,
    priceToSales: ratio(marketCap, positive(year?.revenue)),
    priceToBook: ratio(marketCap, positive(year?.equity)),
  };
}
