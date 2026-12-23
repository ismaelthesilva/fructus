import { useQuery } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { getFundamentals } from "@/adapters";
import { ProUpsell } from "@/components/pro-upsell";
import { useIsFreePlan } from "@/hooks/use-fructus-account";
import { AnimatedToggleGroup, useAmountFormatting, useNumberFormatting } from "@wealthfolio/ui";
import { Button } from "@wealthfolio/ui/components/ui/button";
import { AssetStatCards } from "../asset-stat-cards";
import { valuationOf } from "./fundamentals-metrics";
import { DividendCard, type DividendAsset } from "./dividend-card";
import { FundamentalsTable } from "./fundamentals-table";
import { PillarsCards } from "./pillars-cards";

/** Free plans see the statements of the last two years. */
const FREE_YEARS = 2;

export type FundamentalsView = "statements" | "pillars" | "valuation";

interface FundamentalsTabProps {
  /** Null when the listing has no filings to read. */
  symbol: string | null;
  /** `BVMF` reads the CVM instead of the SEC. */
  exchangeMic?: string;
  view: FundamentalsView;
  /** Latest price in US dollars. */
  price: number;
  /** Present for listings whose dividends can be looked up. */
  dividend?: DividendAsset;
}

export function FundamentalsTab({
  symbol,
  exchangeMic,
  view,
  price,
  dividend,
}: FundamentalsTabProps) {
  const source = exchangeMic === "BVMF" ? "CVM" : "SEC";
  const { t } = useTranslation();
  const isFreePlan = useIsFreePlan();
  const { formatCompactAmount } = useAmountFormatting();
  const { formatDecimal } = useNumberFormatting();
  const [frequency, setFrequency] = useState<"annual" | "quarterly">("annual");
  // Loaded as soon as the listing is opened, then kept for the session.
  const query = useQuery({
    queryKey: ["fundamentals", symbol, exchangeMic],
    queryFn: () => getFundamentals(symbol ?? "", exchangeMic),
    enabled: Boolean(symbol),
    staleTime: Infinity,
    gcTime: 60 * 60 * 1000,
    retry: false,
  });

  const renderFilings = () => {
    const note = (text: string, action?: ReactNode) => (
      <div className="flex flex-col items-center gap-3 py-10 text-center">
        <p className="text-muted-foreground max-w-md text-sm">{text}</p>
        {action}
      </div>
    );
    if (query.data === undefined) {
      if (query.isError) {
        return note(
          t("asset:fundamentals.error", { source }),
          <Button onClick={() => void query.refetch()} disabled={query.isFetching}>
            {query.isFetching ? t("asset:fundamentals.loading") : t("asset:fundamentals.retry")}
          </Button>,
        );
      }
      return note(
        source === "CVM"
          ? t("asset:fundamentals.loading_cvm", { symbol })
          : t("asset:fundamentals.loading"),
      );
    }
    if (!query.data.configured) return note(t("asset:fundamentals.not_configured"));

    const { fundamentals } = query.data;
    if (!fundamentals) return note(t("asset:fundamentals.not_found", { source }));
    const annual = view !== "statements" || isFreePlan || frequency === "annual";
    const all = annual ? fundamentals.annual : fundamentals.quarterly;
    const periods = isFreePlan ? all.slice(0, FREE_YEARS) : all;
    const money = (value: number | null) =>
      value == null ? null : formatCompactAmount(value, fundamentals.currency);
    const multiple = (value: number | null) =>
      value == null ? null : `${formatDecimal(value, { maximumFractionDigits: 1 })}x`;
    const valuation = valuationOf(fundamentals, price);

    return (
      <div className="space-y-4 pb-4">
        {view === "statements" && !isFreePlan && <PillarsCards fundamentals={fundamentals} />}

        <div className="flex flex-wrap items-center justify-between gap-2">
          <p className="text-muted-foreground text-xs">
            {t("asset:fundamentals.source", {
              company: fundamentals.company,
              source: source === "CVM" ? "CVM" : "SEC EDGAR",
            })}
          </p>
          {view === "statements" && !isFreePlan && fundamentals.quarterly.length > 0 && (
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

        {view === "pillars" && <PillarsCards fundamentals={fundamentals} />}

        {view === "statements" && (
          <>
            <p className="text-muted-foreground text-xs">
              {t("asset:fundamentals.unit", { currency: fundamentals.currency })}
            </p>
            <FundamentalsTable
              periods={periods}
              trailing={isFreePlan ? null : fundamentals.trailing}
              annual={annual}
            />
            {isFreePlan && <ProUpsell />}
          </>
        )}

        {view === "valuation" && (
          <>
            <AssetStatCards
              stats={[
                {
                  label: t("asset:fundamentals.rows.marketCap"),
                  value: money(valuation.marketCap),
                },
                { label: "P/E", value: multiple(valuation.priceToEarnings) },
                { label: "P/S", value: multiple(valuation.priceToSales) },
                { label: "P/B", value: multiple(valuation.priceToBook) },
              ]}
            />
            <p className="text-muted-foreground text-xs">
              {t("asset:fundamentals.valuation_note")}
            </p>
          </>
        )}
      </div>
    );
  };

  if (isFreePlan && view !== "statements") return <ProUpsell />;

  if (view !== "pillars") return renderFilings();

  return (
    <div className="space-y-4 pb-4">
      {symbol ? (
        renderFilings()
      ) : (
        <p className="text-muted-foreground text-sm">
          {t("asset:fundamentals.pillars.no_filings")}
        </p>
      )}
      {dividend && <DividendCard {...dividend} />}
    </div>
  );
}
