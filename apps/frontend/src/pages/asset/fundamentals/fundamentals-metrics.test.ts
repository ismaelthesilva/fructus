import { describe, expect, it } from "vitest";

import type { FundamentalsPeriod } from "@/adapters";
import { indicatorsOf, valuationOf } from "./fundamentals-metrics";

const period = (values: Partial<FundamentalsPeriod>): FundamentalsPeriod => ({
  end: "2025-12-31",
  revenue: null,
  operatingIncome: null,
  netIncome: null,
  epsDiluted: null,
  operatingCashFlow: null,
  assets: null,
  liabilities: null,
  equity: null,
  ...values,
});

describe("fundamentals metrics", () => {
  it("computes margins, growth and returns", () => {
    const result = indicatorsOf(
      period({ revenue: 120, netIncome: 30, operatingIncome: 36, equity: 150, liabilities: 300 }),
      period({ revenue: 100 }),
    );
    expect(result.revenueGrowth).toBeCloseTo(0.2);
    expect(result.netMargin).toBeCloseTo(0.25);
    expect(result.operatingMargin).toBeCloseTo(0.3);
    expect(result.returnOnEquity).toBeCloseTo(0.2);
    expect(result.liabilitiesToEquity).toBeCloseTo(2);
  });

  it("leaves out ratios that would mislead", () => {
    const result = indicatorsOf(period({ netIncome: -5, equity: -10 }), undefined);
    expect(result.returnOnEquity).toBeNull();
    expect(result.netMargin).toBeNull();
    const valuation = valuationOf(
      {
        company: "Example",
        annual: [period({ epsDiluted: -1, revenue: 50 })],
        quarterly: [],
        sharesOutstanding: null,
      },
      10,
    );
    expect(valuation).toEqual({
      marketCap: null,
      priceToEarnings: null,
      priceToSales: null,
      priceToBook: null,
    });
  });
});
