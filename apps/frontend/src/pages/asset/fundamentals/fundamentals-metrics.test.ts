import { describe, expect, it } from "vitest";

import { derivedOf, growthOf, valuationOf } from "./fundamentals-metrics";
import { periodFixture as period } from "./fundamentals-fixtures";

describe("fundamentals metrics", () => {
  it("derives EBITDA, margins, returns and net debt", () => {
    const result = derivedOf(
      period({
        revenue: 200,
        operatingIncome: 40,
        depreciation: 10,
        netIncome: 30,
        equity: 150,
        debt: 120,
        cash: 20,
      }),
    );
    expect(result.ebitda).toBe(50);
    expect(result.ebitdaMargin).toBeCloseTo(0.25);
    expect(result.netMargin).toBeCloseTo(0.15);
    expect(result.returnOnEquity).toBeCloseTo(0.2);
    expect(result.netDebt).toBe(100);
    expect(result.netDebtToEbitda).toBeCloseTo(2);
  });

  it("leaves out ratios that would mislead", () => {
    const result = derivedOf(period({ netIncome: -5, equity: -10, debt: 5 }));
    expect(result.returnOnEquity).toBeNull();
    expect(result.netDebt).toBeNull();
    expect(growthOf(-1, 5, 3)).toBeNull();
    expect(growthOf(10, -5, 3)?.yearly).toBeNull();
    expect(growthOf(100, 121, 2)?.yearly).toBeCloseTo(0.1);
    const valuation = valuationOf(
      {
        company: "Example",
        currency: "USD",
        annual: [period({ epsDiluted: -1, revenue: 50 })],
        quarterly: [],
        trailing: null,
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
