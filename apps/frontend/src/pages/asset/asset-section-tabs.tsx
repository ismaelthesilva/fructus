import type { ComponentType } from "react";

import { Icons } from "@wealthfolio/ui/components/ui/icons";

import { cn } from "@/lib/utils";

export interface AssetSection<T extends string> {
  value: T;
  label: string;
  icon: ComponentType<{ className?: string }>;
}

export const ASSET_SECTION_ICONS = {
  about: Icons.Info,
  holdings: Icons.Briefcase,
  activities: Icons.Receipt,
  snapshots: Icons.Calendar,
  quotes: Icons.TrendingUp,
  statements: Icons.FileText,
  pillars: Icons.CheckCircle,
  valuation: Icons.DollarSign,
};

interface AssetSectionTabsProps<T extends string> {
  items: AssetSection<T>[];
  value: T;
  onValueChange: (value: T) => void;
  label: string;
}

/** Icon tabs of the asset page; they scroll sideways when they do not fit. */
export function AssetSectionTabs<T extends string>({
  items,
  value,
  onValueChange,
  label,
}: AssetSectionTabsProps<T>) {
  return (
    <nav aria-label={label} className="scrollbar-hide flex gap-1 overflow-x-auto border-b">
      {items.map(({ value: itemValue, label: itemLabel, icon: Icon }) => {
        const selected = itemValue === value;
        return (
          <button
            key={itemValue}
            type="button"
            aria-current={selected ? "page" : undefined}
            onClick={() => onValueChange(itemValue)}
            className={cn(
              "-mb-px flex shrink-0 flex-col items-center gap-1 border-b-2 px-4 py-2 text-xs font-medium whitespace-nowrap transition-colors sm:flex-row sm:gap-2 sm:text-sm",
              selected
                ? "border-primary text-primary"
                : "text-muted-foreground hover:text-foreground border-transparent",
            )}
          >
            <Icon className="size-4" />
            {itemLabel}
          </button>
        );
      })}
    </nav>
  );
}
