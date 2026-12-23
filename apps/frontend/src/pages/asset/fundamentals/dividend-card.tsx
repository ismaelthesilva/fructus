import { useQuery } from "@tanstack/react-query";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { fetchDividends } from "@/adapters";
import { cn } from "@/lib/utils";
import { useAmountFormatting, useNumberFormatting } from "@wealthfolio/ui";
import { Button } from "@wealthfolio/ui/components/ui/button";
import { Input } from "@wealthfolio/ui/components/ui/input";
import { DIVIDEND_TARGETS, yearlyDividend } from "./pillars";

const AVERAGE_YEARS = 5;

export interface DividendAsset {
  symbol: string;
  exchangeMic?: string;
  currency: string;
  /** Latest price, in the same currency. */
  price: number;
}

export function DividendCard({ symbol, exchangeMic, currency, price }: DividendAsset) {
  const { t } = useTranslation();
  const { formatAmount, formatPrice } = useAmountFormatting();
  const { formatPercent } = useNumberFormatting();
  const inputId = useId();
  const [typed, setTyped] = useState<string | null>(null);
  // Asking the market data provider is the user's choice.
  const query = useQuery({
    queryKey: ["asset-dividends", symbol, exchangeMic, currency],
    queryFn: () => {
      const start = new Date();
      start.setFullYear(start.getFullYear() - AVERAGE_YEARS);
      return fetchDividends(symbol, {
        exchangeMic,
        instrumentType: "EQUITY",
        quoteCcy: currency,
        startDate: start.toISOString().slice(0, 10),
      });
    },
    enabled: false,
    staleTime: Infinity,
    retry: false,
  });

  const lastYear = query.data ? yearlyDividend(query.data, 1) : 0;
  const average = query.data ? yearlyDividend(query.data, AVERAGE_YEARS) : 0;
  const dividend = typed == null ? lastYear : Number(typed) || 0;
  const currentYield = price > 0 && dividend > 0 ? dividend / price : null;

  return (
    <section className="bg-card space-y-3 rounded-lg border p-3">
      <h3 className="text-base font-semibold">{t("asset:fundamentals.dividend.title")}</h3>
      {!query.data ? (
        <div className="flex flex-col items-start gap-2">
          <p className="text-muted-foreground text-sm">
            {query.isError
              ? t("asset:fundamentals.dividend.error")
              : t("asset:fundamentals.dividend.intro", { symbol })}
          </p>
          <Button onClick={() => void query.refetch()} disabled={query.isFetching}>
            {query.isFetching
              ? t("asset:fundamentals.loading")
              : t("asset:fundamentals.dividend.load")}
          </Button>
        </div>
      ) : (
        <>
          <div className="flex flex-wrap items-end gap-4">
            <label htmlFor={inputId} className="space-y-1 text-sm">
              <span className="text-muted-foreground block">
                {t("asset:fundamentals.dividend.perShare", { currency })}
              </span>
              <Input
                id={inputId}
                type="number"
                min="0"
                step="0.01"
                className="w-32"
                value={typed ?? Number(lastYear.toFixed(4))}
                onChange={(event) => setTyped(event.target.value)}
              />
            </label>
            <Button variant="outline" size="sm" onClick={() => setTyped(average.toFixed(4))}>
              {t("asset:fundamentals.dividend.average", { years: AVERAGE_YEARS })}
            </Button>
            <Button variant="outline" size="sm" onClick={() => setTyped(null)}>
              {t("asset:fundamentals.dividend.lastYear")}
            </Button>
            <p className="ms-auto text-sm">
              {t("asset:fundamentals.dividend.yield")}{" "}
              <span className="text-2xl font-semibold tabular-nums">
                {currentYield == null ? "—" : formatPercent(currentYield)}
              </span>
              <span className="text-muted-foreground block text-end text-xs">
                {t("asset:fundamentals.dividend.price", { price: formatPrice(price, currency) })}
              </span>
            </p>
          </div>
          <ul className="grid grid-cols-2 gap-2 md:grid-cols-4">
            {DIVIDEND_TARGETS.map((target) => {
              const ceiling = dividend > 0 ? dividend / target : null;
              const reached = ceiling != null && price > 0 && price <= ceiling;
              return (
                <li
                  key={target}
                  className={cn(
                    "rounded-lg border p-3",
                    reached ? "border-success-subtle-border bg-success-subtle" : "bg-muted/40",
                  )}
                >
                  <p className="text-sm font-medium">{formatPercent(target, { digits: 0 })}</p>
                  <p className="text-xl font-semibold tabular-nums">
                    {ceiling == null ? "—" : formatAmount(ceiling, currency)}
                  </p>
                  <p className="text-muted-foreground text-xs">
                    {reached
                      ? t("asset:fundamentals.dividend.reached")
                      : t("asset:fundamentals.dividend.above")}
                  </p>
                </li>
              );
            })}
          </ul>
          <p className="text-muted-foreground text-xs">{t("asset:fundamentals.dividend.note")}</p>
        </>
      )}
    </section>
  );
}
