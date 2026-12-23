import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router-dom";

import { Badge, Card, Input, useAmountFormatting, useDateFormatting } from "@wealthfolio/ui";
import { Skeleton } from "@wealthfolio/ui/components/ui/skeleton";
import { Switch } from "@wealthfolio/ui/components/ui/switch";

import { TickerAvatar } from "@/components/ticker-avatar";
import { formatOptionSubtitle, parseOccSymbol } from "@/lib/occ-symbol";
import type { LatestQuoteSnapshot } from "@/lib/types";
import type { ParsedAsset } from "./asset-utils";
import { AssetActionsMenu, LatestQuoteCell, QuoteStateContext } from "./assets-table";

interface AssetsCardGridProps {
  assets: ParsedAsset[];
  latestQuotes: Record<string, LatestQuoteSnapshot>;
  heldAssetIds: Set<string> | null;
  isLoading?: boolean;
  onEdit: (asset: ParsedAsset) => void;
  onDelete: (asset: ParsedAsset) => void;
  onUpdateQuotes: (asset: ParsedAsset) => void;
  onRefetchQuotes: (asset: ParsedAsset) => void;
  isUpdatingQuotes?: boolean;
  isRefetchingQuotes?: boolean;
}

export function AssetsCardGrid({
  assets,
  latestQuotes,
  heldAssetIds,
  isLoading,
  onEdit,
  onDelete,
  onUpdateQuotes,
  onRefetchQuotes,
  isUpdatingQuotes,
  isRefetchingQuotes,
}: AssetsCardGridProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const formatting = useAmountFormatting();
  const dateFormatting = useDateFormatting();
  const [search, setSearch] = useState("");
  const [heldOnly, setHeldOnly] = useState(true);

  const shown = useMemo(() => {
    const query = search.trim().toLowerCase();
    return assets
      .filter((asset) => !heldOnly || heldAssetIds == null || heldAssetIds.has(asset.id))
      .filter((asset) =>
        [asset.displayCode, asset.name].some((value) => value?.toLowerCase().includes(query)),
      )
      .sort((a, b) => (a.displayCode ?? "").localeCompare(b.displayCode ?? ""));
  }, [assets, heldAssetIds, heldOnly, search]);

  const quoteState = useMemo(
    () => ({ latestQuotes, isUpdatingQuotes, isRefetchingQuotes }),
    [latestQuotes, isUpdatingQuotes, isRefetchingQuotes],
  );

  const gridClassName = "grid grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-3";

  if (isLoading) {
    return (
      <div className={gridClassName}>
        {Array.from({ length: 6 }, (_, index) => (
          <Skeleton key={index} className="h-36" />
        ))}
      </div>
    );
  }

  return (
    <QuoteStateContext value={quoteState}>
      <div className="flex flex-wrap items-center gap-3">
        <Input
          type="search"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          placeholder={t("asset:mobileTable.search_placeholder")}
          aria-label={t("asset:mobileTable.search_placeholder")}
          className="max-w-xs"
        />
        <label className="text-muted-foreground ms-auto flex items-center gap-2 text-sm">
          <Switch checked={heldOnly} onCheckedChange={setHeldOnly} />
          {t("asset:securities.held_only")}
        </label>
      </div>

      {shown.length === 0 ? (
        <p className="text-muted-foreground py-10 text-center text-sm">
          {t("asset:securities.empty")}
        </p>
      ) : (
        <ul className={gridClassName}>
          {shown.map((asset) => {
            const option = parseOccSymbol(asset.displayCode ?? "");
            const symbol =
              option?.underlying ?? asset.displayCode ?? asset.name ?? t("asset:table.unknown");
            const subtitle = option
              ? formatOptionSubtitle(option, asset.quoteCcy, { ...formatting, ...dateFormatting })
              : (asset.name ?? "—");
            return (
              <li key={asset.id}>
                <Card className="hover:border-primary flex h-full flex-col gap-3 p-4 transition-colors">
                  <div className="flex items-start gap-2">
                    <button
                      type="button"
                      data-testid={`security-${asset.instrumentType}-${asset.displayCode}`}
                      onClick={() => navigate(`/holdings/${encodeURIComponent(asset.id)}`)}
                      className="focus-visible:ring-ring flex min-w-0 flex-1 items-center gap-3 rounded-md text-start focus-visible:ring-2"
                    >
                      <TickerAvatar
                        symbol={option?.underlying ?? asset.displayCode ?? ""}
                        exchangeMic={asset.instrumentExchangeMic}
                        instrumentType={asset.instrumentType}
                        assetId={asset.id}
                        className="size-11 shrink-0"
                      />
                      <span className="min-w-0">
                        <Badge
                          variant="secondary"
                          className="bg-info-subtle text-info-subtle-foreground max-w-full"
                        >
                          <span className="truncate">{symbol}</span>
                        </Badge>
                        <span className="mt-1 line-clamp-2 block text-sm font-medium">
                          {subtitle}
                        </span>
                      </span>
                    </button>
                    <AssetActionsMenu
                      asset={asset}
                      onEdit={onEdit}
                      onDelete={onDelete}
                      onUpdateQuotes={onUpdateQuotes}
                      onRefetchQuotes={onRefetchQuotes}
                    />
                  </div>
                  <div className="mt-auto flex items-end justify-between gap-2 border-t pt-3">
                    <span className="text-muted-foreground truncate text-xs">
                      {[asset.exchangeName, asset.quoteCcy].filter(Boolean).join(" · ")}
                    </span>
                    <LatestQuoteCell asset={asset} />
                  </div>
                </Card>
              </li>
            );
          })}
        </ul>
      )}
    </QuoteStateContext>
  );
}
