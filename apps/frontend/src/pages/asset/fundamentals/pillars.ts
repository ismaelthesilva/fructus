import type { Fundamentals } from "@/adapters";
import { derivedOf, growthOf, latestOf } from "./fundamentals-metrics";

export const PILLAR_YEARS = 5;
/** "Stable": the worst fall allowed from one year to the next. */
export const MAX_YEARLY_DROP = 0.1;
export const MIN_RETURN_ON_EQUITY = 0.15;
export const MIN_NET_MARGIN = 0.15;
export const MAX_NET_DEBT_TO_EBITDA = 3;
export const DIVIDEND_TARGETS = [0.06, 0.07, 0.08, 0.1];

export type PillarStatus = "pass" | "fail" | "unknown";

export interface Pillar {
  key: "revenue" | "netIncome" | "returnOnEquity" | "netMargin" | "netDebtToEbitda";
  status: PillarStatus;
  value: number | null;
  /** Oldest first; only for the two five-year pillars. */
  history?: (number | null)[];
}

const judge = (passes: boolean): PillarStatus => (passes ? "pass" : "fail");

/** Five years that end no lower than they started, never losing money or falling hard. */
function steady(key: "revenue" | "netIncome", history: (number | null)[]): Pillar {
  const values = history.filter((value): value is number => value != null);
  if (values.length < PILLAR_YEARS) return { key, status: "unknown", value: null, history };
  const holds = values.every(
    (value, i) => value > 0 && (i === 0 || value >= values[i - 1] * (1 - MAX_YEARLY_DROP)),
  );
  return {
    key,
    status: judge(holds && values[values.length - 1] >= values[0]),
    value: growthOf(values[0], values[values.length - 1], PILLAR_YEARS - 1)?.yearly ?? null,
    history,
  };
}

function atLeast(key: "returnOnEquity" | "netMargin", value: number | null, minimum: number) {
  return { key, value, status: value == null ? "unknown" : judge(value >= minimum) } as Pillar;
}

export function pillarsOf(fundamentals: Fundamentals): Pillar[] {
  const years = fundamentals.annual.slice(0, PILLAR_YEARS).reverse();
  const latest = latestOf(fundamentals);
  const derived = latest ? derivedOf(latest) : null;

  let leverage: Pillar = { key: "netDebtToEbitda", status: "unknown", value: null };
  if (derived?.netDebt != null && derived.netDebt <= 0) {
    // More cash than debt passes whatever the EBITDA.
    leverage = { ...leverage, status: "pass", value: 0 };
  } else if (derived?.netDebt != null && derived.ebitda != null) {
    const value = derived.netDebtToEbitda;
    leverage = {
      ...leverage,
      value,
      status: judge(value != null && value <= MAX_NET_DEBT_TO_EBITDA),
    };
  }

  return [
    steady(
      "revenue",
      years.map((year) => year.revenue),
    ),
    steady(
      "netIncome",
      years.map((year) => year.netIncome),
    ),
    atLeast("returnOnEquity", derived?.returnOnEquity ?? null, MIN_RETURN_ON_EQUITY),
    atLeast("netMargin", derived?.netMargin ?? null, MIN_NET_MARGIN),
    leverage,
  ];
}

const YEAR_SECONDS = 365 * 24 * 60 * 60;

/** Dividend per share paid over the last `years`, as a yearly average. */
export function yearlyDividend(
  events: { amount: number; date: number }[],
  years: number,
  now = Date.now() / 1000,
) {
  const total = events
    .filter((event) => event.date > now - years * YEAR_SECONDS && event.date <= now)
    .reduce((sum, event) => sum + event.amount, 0);
  return total / years;
}
