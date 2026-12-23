import { useTranslation } from "react-i18next";

import type { FundamentalsPeriod } from "@/adapters";
import { cn } from "@/lib/utils";
import { useDateFormatting, useNumberFormatting } from "@wealthfolio/ui";
import { Popover, PopoverContent, PopoverTrigger } from "@wealthfolio/ui/components/ui/popover";
import { derivedOf, growthOf } from "./fundamentals-metrics";

type Kind = "money" | "percent" | "multiple";
type Tone = "income" | "addback" | "balance" | "returns" | "cash";

interface Column {
  key: string;
  tone: Tone;
  kind: Kind;
  value: (period: FundamentalsPeriod) => number | null;
}

/** Column order and colors follow the spreadsheet investors already read. */
const COLUMNS: Column[] = [
  { key: "revenue", tone: "income", kind: "money", value: (p) => p.revenue },
  { key: "ebitda", tone: "income", kind: "money", value: (p) => derivedOf(p).ebitda },
  { key: "ebitdaMargin", tone: "income", kind: "percent", value: (p) => derivedOf(p).ebitdaMargin },
  {
    key: "depreciation",
    tone: "addback",
    kind: "money",
    value: (p) => (p.depreciation == null ? null : -p.depreciation),
  },
  { key: "ebit", tone: "income", kind: "money", value: (p) => p.operatingIncome },
  { key: "financialResult", tone: "income", kind: "money", value: (p) => p.financialResult },
  {
    key: "incomeTaxes",
    tone: "income",
    kind: "money",
    value: (p) => (p.incomeTaxes == null ? null : -p.incomeTaxes),
  },
  { key: "discontinued", tone: "income", kind: "money", value: (p) => p.discontinued },
  { key: "netIncome", tone: "income", kind: "money", value: (p) => p.netIncome },
  { key: "netMargin", tone: "income", kind: "percent", value: (p) => derivedOf(p).netMargin },
  { key: "equity", tone: "balance", kind: "money", value: (p) => p.equity },
  {
    key: "returnOnEquity",
    tone: "returns",
    kind: "percent",
    value: (p) => derivedOf(p).returnOnEquity,
  },
  { key: "cash", tone: "cash", kind: "money", value: (p) => p.cash },
  { key: "debt", tone: "balance", kind: "money", value: (p) => p.debt },
  { key: "netDebt", tone: "balance", kind: "money", value: (p) => derivedOf(p).netDebt },
  {
    key: "netDebtToEbitda",
    tone: "balance",
    kind: "multiple",
    value: (p) => derivedOf(p).netDebtToEbitda,
  },
];

const HEADER: Record<Tone, string> = {
  income: "bg-success-subtle text-success-subtle-foreground",
  addback: "bg-info-subtle text-info-subtle-foreground",
  balance: "bg-destructive-subtle text-destructive-subtle-foreground",
  returns: "bg-warning-subtle text-warning-subtle-foreground",
  cash: "bg-warning-subtle text-warning-subtle-foreground",
};

interface FundamentalsTableProps {
  /** Newest first. */
  periods: FundamentalsPeriod[];
  trailing: FundamentalsPeriod | null;
  annual: boolean;
}

export function FundamentalsTable({ periods, trailing, annual }: FundamentalsTableProps) {
  const { t } = useTranslation();
  const { formatPercent, formatDecimal } = useNumberFormatting();
  const { formatCalendarDate } = useDateFormatting();

  const millions = (value: number) =>
    formatDecimal(value / 1_000_000, { maximumFractionDigits: 0 });
  const format = (kind: Kind, value: number) =>
    kind === "money"
      ? millions(value)
      : kind === "percent"
        ? formatPercent(value, { digits: 0 })
        : formatDecimal(value, { maximumFractionDigits: 2 });
  const periodLabel = (period: FundamentalsPeriod) =>
    annual
      ? period.end.slice(0, 4)
      : formatCalendarDate(period.end, { month: "2-digit", year: "numeric" });

  // Oldest first, as a spreadsheet reads; the trailing twelve months close it.
  const rows = [...periods].reverse();

  const heading = (column: Column) => {
    const label = t(`asset:fundamentals.columns.${column.key}`);
    const known = rows.filter((period) => column.value(period) != null);
    const first = known[0];
    const last = known[known.length - 1];
    const years = first && last ? Number(last.end.slice(0, 4)) - Number(first.end.slice(0, 4)) : 0;
    const growth =
      annual && column.kind === "money" && first && last
        ? growthOf(column.value(first), column.value(last), years)
        : null;
    if (!growth) return label;
    return (
      <Popover>
        <PopoverTrigger className="font-semibold underline decoration-dotted underline-offset-4">
          {label}
        </PopoverTrigger>
        <PopoverContent className="w-64">
          <p className="text-sm font-semibold">{label}</p>
          <p className="text-muted-foreground text-xs">
            {periodLabel(first)} → {periodLabel(last)}
          </p>
          <dl className="mt-3 grid grid-cols-3 gap-2 text-sm">
            {(
              [
                ["gain", millions(growth.gain)],
                ["change", formatPercent(growth.change, { digits: 0 })],
                ["yearly", growth.yearly == null ? "—" : formatPercent(growth.yearly)],
              ] as const
            ).map(([key, value]) => (
              <div key={key}>
                <dd className="font-semibold tabular-nums">{value}</dd>
                <dt className="text-muted-foreground text-xs">
                  {t(`asset:fundamentals.growth.${key}`)}
                </dt>
              </div>
            ))}
          </dl>
        </PopoverContent>
      </Popover>
    );
  };

  const row = (period: FundamentalsPeriod, label: string, highlighted: boolean) => (
    <tr key={label} className={cn("border-t", highlighted && "bg-warning-subtle")}>
      <th scope="row" className="bg-card sticky start-0 z-10 px-3 py-1.5 text-start font-semibold">
        {label}
      </th>
      {COLUMNS.map((column) => {
        const value = column.value(period);
        return (
          <td
            key={column.key}
            className={cn(
              "px-3 py-1.5 text-end tabular-nums",
              value != null && value < 0 && "text-loss",
              column.key === "netIncome" && "bg-muted/40 font-medium",
            )}
          >
            {value == null ? "—" : format(column.kind, value)}
          </td>
        );
      })}
    </tr>
  );

  return (
    <div className="bg-card overflow-x-auto rounded-lg border">
      <table className="w-full text-sm whitespace-nowrap">
        <thead>
          <tr>
            <th scope="col" className="bg-card sticky start-0 z-10 px-3 py-2 text-start">
              {t(annual ? "asset:fundamentals.year" : "asset:fundamentals.quarter")}
            </th>
            {COLUMNS.map((column) => (
              <th
                key={column.key}
                scope="col"
                className={cn("px-3 py-2 text-end font-semibold", HEADER[column.tone])}
              >
                {heading(column)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((period) => row(period, periodLabel(period), false))}
          {annual && trailing && row(trailing, t("asset:fundamentals.trailing"), true)}
        </tbody>
      </table>
    </div>
  );
}
