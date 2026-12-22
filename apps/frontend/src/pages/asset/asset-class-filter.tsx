import { useTranslation } from "react-i18next";

import { Icons } from "@wealthfolio/ui/components/ui/icons";

import { cn } from "@/lib/utils";
import { ASSET_CLASSES, type AssetClass, type AssetClassFilterValue } from "./asset-classes";

const CLASS_ICONS = {
  all: Icons.LayoutDashboard,
  equity: Icons.TrendingUp,
  crypto: Icons.Coins,
  bond: Icons.FileText,
  option: Icons.ArrowLeftRight,
  fx: Icons.DollarSign,
  metal: Icons.Star,
  other: Icons.MoreHorizontal,
};

interface AssetClassFilterProps {
  counts: Map<AssetClass, number>;
  value: AssetClassFilterValue;
  onChange: (value: AssetClassFilterValue) => void;
}

/** A horizontal strip on narrow screens, a sidebar on wide ones. */
export function AssetClassFilter({ counts, value, onChange }: AssetClassFilterProps) {
  const { t } = useTranslation();
  const total = Array.from(counts.values()).reduce((sum, count) => sum + count, 0);
  const items: { id: AssetClassFilterValue; count: number }[] = [
    { id: "all", count: total },
    ...ASSET_CLASSES.filter((id) => counts.has(id)).map((id) => ({ id, count: counts.get(id)! })),
  ];

  return (
    <nav
      aria-label={t("asset:securities.filter_by_class")}
      className="scrollbar-hide flex gap-2 overflow-x-auto xl:flex-col xl:gap-1 xl:overflow-visible"
    >
      {items.map(({ id, count }) => {
        const Icon = CLASS_ICONS[id];
        const selected = value === id;
        return (
          <button
            key={id}
            type="button"
            aria-pressed={selected}
            onClick={() => onChange(id)}
            className={cn(
              "flex shrink-0 items-center gap-2 rounded-full border px-3 py-1.5 text-sm font-medium whitespace-nowrap transition-colors xl:rounded-md xl:border-transparent",
              selected
                ? "border-primary bg-primary/10 text-primary"
                : "text-muted-foreground hover:bg-muted hover:text-foreground",
            )}
          >
            <Icon className="size-4" />
            <span className="xl:flex-1 xl:text-start">{t(`asset:securities.classes.${id}`)}</span>
            <span className="text-xs tabular-nums opacity-70">{count}</span>
          </button>
        );
      })}
    </nav>
  );
}
