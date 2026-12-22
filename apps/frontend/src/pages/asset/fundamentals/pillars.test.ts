import { describe, expect, it } from "vitest";

import { periodFixture } from "./fundamentals-fixtures";
import { pillarsOf, yearlyDividend } from "./pillars";

const year = (end: number, values: Parameters<typeof periodFixture>[0]) =>
  periodFixture({ end: `${end}-12-31`, ...values });

/** Newest first, as the API sends them. */
const company = (revenue: number[], latest: Parameters<typeof periodFixture>[0] = {}) => ({
  company: "Example",
  currency: "USD",
  annual: revenue
    .map((value, i) => year(2021 + i, { revenue: value, netIncome: value * 0.2 }))
    .reverse(),
  quarterly: [],
  trailing: periodFixture(latest),
  sharesOutstanding: null,
});

const status = (result: ReturnType<typeof pillarsOf>) => result.map((pillar) => pillar.status);

describe("pillarsOf", () => {
  it("passes a steady, profitable company with little debt", () => {
    const result = pillarsOf(
      company([100, 110, 105, 120, 130], {
        revenue: 130,
        netIncome: 30,
        equity: 150,
        operatingIncome: 40,
        depreciation: 10,
        debt: 120,
        cash: 20,
      }),
    );
    expect(status(result)).toEqual(["pass", "pass", "pass", "pass", "pass"]);
    expect(result[4].value).toBeCloseTo(2);
  });

  it("fails a hard fall, weak returns and heavy debt", () => {
    const result = pillarsOf(
      company([100, 130, 100, 120, 140], {
        revenue: 140,
        netIncome: 7,
        equity: 150,
        operatingIncome: 10,
        depreciation: 0,
        debt: 50,
        cash: 0,
      }),
    );
    expect(status(result)).toEqual(["fail", "fail", "fail", "fail", "fail"]);
  });

  it("never passes a pillar without data, but net cash passes without EBITDA", () => {
    const result = pillarsOf(company([100, 110], { debt: 1, cash: 5 }));
    expect(status(result)).toEqual(["unknown", "unknown", "unknown", "unknown", "pass"]);
  });
});

it("averages the dividends of the years asked for", () => {
  const day = 24 * 60 * 60;
  const events = [
    { amount: 2, date: 4000 * day - 10 * day },
    { amount: 3, date: 4000 * day - 400 * day },
    { amount: 9, date: 4000 * day + day },
  ];
  expect(yearlyDividend(events, 1, 4000 * day)).toBe(2);
  expect(yearlyDividend(events, 5, 4000 * day)).toBe(1);
});
