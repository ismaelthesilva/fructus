import { Card } from "@wealthfolio/ui/components/ui/card";

export interface AssetStat {
  label: string;
  value: string | null | undefined;
}

/** Facts about the asset, two per row on a phone. A fact with no value is left out. */
export function AssetStatCards({ stats }: { stats: AssetStat[] }) {
  const known = stats.filter((stat) => stat.value);
  if (known.length === 0) return null;

  return (
    <dl className="grid grid-cols-2 gap-3 md:grid-cols-4">
      {known.map((stat) => (
        <Card key={stat.label} className="p-3">
          <dt className="text-muted-foreground text-xs">{stat.label}</dt>
          <dd className="mt-1 text-sm font-semibold break-words">{stat.value}</dd>
        </Card>
      ))}
    </dl>
  );
}
