import { useQuery } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { getFundamentals, type FundamentalsPeriod } from "@/adapters";
import { ProUpsell } from "@/components/pro-upsell";
import { useIsFreePlan } from "@/hooks/use-fructus-account";
import { cn } from "@/lib/utils";
import {
  AnimatedToggleGroup,
  useAmountFormatting,
  useDateFormatting,
  useNumberFormatting,
} from "@wealthfolio/ui";
import { Button } from "@wealthfolio/ui/components/ui/button";
import { AssetStatCards } from "../asset-stat-cards";
import { indicatorsOf, valuationOf } from "./fundamentals-metrics";

/** Free plans see the statements of the last two years. */
const FREE_YEARS = 2;

export type FundamentalsView = "statements" | "kpis" | "valuation";

interface FundamentalsTabProps {
  symbol: string;
  view: FundamentalsView;
  /** Latest price in US dollars. */
  price: number;
}

interface Row {
  label: string;
  values: (string | null)[];
}

function StatementTable({
  title,
  tone,
  columns,
  rows,
}: {
  title: string;
  tone: "primary" | "success";
  columns: string[];
  rows: Row[];
}) {
  const head = tone === "primary" ? "bg-primary/10 text-primary" : "bg-success/10 text-success";
  return (
    <div className="bg-card overflow-x-auto rounded-lg border">
      <table className="w-full text-sm whitespace-nowrap">
        <thead>
          <tr className={head}>
            <th scope="col" className="bg-card sticky start-0 p-0 text-start">
              <span className={cn("block px-3 py-2", head)}>{title}</span>
            </th>
            {columns.map((column) => (
              <th key={column} scope="col" className="px-3 py-2 text-end font-medium">
                {column}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.label} className="border-t">
              <th scope="row" className="bg-card sticky start-0 px-3 py-2 text-start font-medium">
                {row.label}
              </th>
              {row.values.map((value, index) => (
                <td key={columns[index]} className="px-3 py-2 text-end tabular-nums">
                  {value ?? "—"}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function FundamentalsTab({ symbol, view, price }: FundamentalsTabProps) {
  const { t } = useTranslation();
  const isFreePlan = useIsFreePlan();
  const { formatCompactAmount } = useAmountFormatting();
  const { formatPercent, formatDecimal } = useNumberFormatting();
  const { formatCalendarDate } = useDateFormatting();
  const [frequency, setFrequency] = useState<"annual" | "quarterly">("annual");
  // Asking the SEC is the user's choice, never a side effect of opening the page.
  const query = useQuery({
    queryKey: ["fundamentals", symbol],
    queryFn: () => getFundamentals(symbol),
    enabled: false,
    staleTime: Infinity,
    gcTime: 60 * 60 * 1000,
    retry: false,
  });

  if (isFreePlan && view !== "statements") return <ProUpsell />;

  const note = (text: string, action?: ReactNode) => (
    <div className="flex flex-col items-center gap-3 py-10 text-center">
      <p className="text-muted-foreground max-w-md text-sm">{text}</p>
      {action}
    </div>
  );
  const load = (label: string) => (
    <Button onClick={() => void query.refetch()} disabled={query.isFetching}>
      {query.isFetching ? t("asset:fundamentals.loading") : label}
    </Button>
  );

  if (query.data === undefined) {
    return query.isError
      ? note(t("asset:fundamentals.error"), load(t("asset:fundamentals.retry")))
      : note(t("asset:fundamentals.intro", { symbol }), load(t("asset:fundamentals.load")));
  }
  if (!query.data.configured) return note(t("asset:fundamentals.not_configured"));

  const { fundamentals } = query.data;
  if (!fundamentals) return note(t("asset:fundamentals.not_found"));
  const annual = isFreePlan || frequency === "annual";
  const all = annual ? fundamentals.annual : fundamentals.quarterly;
  const periods = isFreePlan ? all.slice(0, FREE_YEARS) : all;
  const columns = periods.map((period) => formatCalendarDate(period.end));
  const money = (value: number | null) =>
    value == null ? null : formatCompactAmount(value, "USD");
  const percent = (value: number | null) => (value == null ? null : formatPercent(value));
  const multiple = (value: number | null) =>
    value == null ? null : `${formatDecimal(value, { maximumFractionDigits: 1 })}x`;
  const row = (
    key: string,
    pick: (period: FundamentalsPeriod, index: number) => string | null,
  ) => ({
    label: t(`asset:fundamentals.rows.${key}`),
    values: periods.map(pick),
  });
  const valuation = valuationOf(fundamentals, price);

  return (
    <div className="space-y-4 pb-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-muted-foreground text-xs">
          {t("asset:fundamentals.source", { company: fundamentals.company })}
        </p>
        {view !== "valuation" && !isFreePlan && (
          <AnimatedToggleGroup
            items={[
              { value: "annual" as const, label: t("asset:fundamentals.annual") },
              { value: "quarterly" as const, label: t("asset:fundamentals.quarterly") },
            ]}
            value={frequency}
            onValueChange={setFrequency}
            className="text-sm"
          />
        )}
      </div>

      {view === "statements" && (
        <>
          <StatementTable
            title={t("asset:fundamentals.income")}
            tone="primary"
            columns={columns}
            rows={[
              row("revenue", (p) => money(p.revenue)),
              row("operatingIncome", (p) => money(p.operatingIncome)),
              row("netIncome", (p) => money(p.netIncome)),
              row("epsDiluted", (p) =>
                p.epsDiluted == null
                  ? null
                  : formatDecimal(p.epsDiluted, { maximumFractionDigits: 2 }),
              ),
              row("operatingCashFlow", (p) => money(p.operatingCashFlow)),
            ]}
          />
          <StatementTable
            title={t("asset:fundamentals.balance")}
            tone="success"
            columns={columns}
            rows={[
              row("assets", (p) => money(p.assets)),
              row("liabilities", (p) => money(p.liabilities)),
              row("equity", (p) => money(p.equity)),
            ]}
          />
          {isFreePlan && <ProUpsell />}
        </>
      )}

      {view === "kpis" && (
        <StatementTable
          title={t("asset:fundamentals.indicators")}
          tone="primary"
          columns={columns}
          rows={(
            [
              "revenueGrowth",
              "operatingMargin",
              "netMargin",
              "returnOnEquity",
              "liabilitiesToEquity",
            ] as const
          )
            // Returns over one quarter are not comparable with yearly ones, and the
            // previous quarter is not the right base for growth.
            .filter((key) => annual || (key !== "returnOnEquity" && key !== "revenueGrowth"))
            .map((key) =>
              row(key, (period, index) => percent(indicatorsOf(period, periods[index + 1])[key])),
            )}
        />
      )}

      {view === "valuation" && (
        <>
          <AssetStatCards
            stats={[
              { label: t("asset:fundamentals.rows.marketCap"), value: money(valuation.marketCap) },
              { label: "P/E", value: multiple(valuation.priceToEarnings) },
              { label: "P/S", value: multiple(valuation.priceToSales) },
              { label: "P/B", value: multiple(valuation.priceToBook) },
            ]}
          />
          <p className="text-muted-foreground text-xs">{t("asset:fundamentals.valuation_note")}</p>
        </>
      )}
    </div>
  );
}
