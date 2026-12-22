import { useTranslation } from "react-i18next";

import type { Fundamentals } from "@/adapters";
import { cn } from "@/lib/utils";
import { Icons, useNumberFormatting } from "@wealthfolio/ui";
import {
  MAX_NET_DEBT_TO_EBITDA,
  MAX_YEARLY_DROP,
  MIN_NET_MARGIN,
  MIN_RETURN_ON_EQUITY,
  pillarsOf,
  type Pillar,
  type PillarStatus,
} from "./pillars";

const TONE: Record<PillarStatus, string> = {
  pass: "border-success/40 bg-success/10",
  fail: "border-destructive/40 bg-destructive/10",
  unknown: "bg-muted/40",
};

function Bars({ values }: { values: (number | null)[] }) {
  const max = Math.max(...values.map((value) => Math.abs(value ?? 0)), 1);
  return (
    <div className="flex h-8 items-end gap-1" aria-hidden="true">
      {values.map((value, index) => (
        <span
          key={index}
          className={cn(
            "w-full rounded-sm",
            (value ?? 0) < 0 ? "bg-destructive/60" : "bg-foreground/30",
          )}
          style={{ height: `${Math.max((Math.abs(value ?? 0) / max) * 100, 4)}%` }}
        />
      ))}
    </div>
  );
}

export function PillarsCards({ fundamentals }: { fundamentals: Fundamentals }) {
  const { t } = useTranslation();
  const { formatPercent, formatDecimal } = useNumberFormatting();
  const pillars = pillarsOf(fundamentals);
  const passed = pillars.filter((pillar) => pillar.status === "pass").length;

  const percent = (value: number, digits = 0) => formatPercent(value, { digits });
  const shown = (pillar: Pillar) => {
    if (pillar.value == null) return "—";
    if (pillar.key === "netDebtToEbitda") {
      return `${formatDecimal(pillar.value, { maximumFractionDigits: 2 })}x`;
    }
    return percent(pillar.value, pillar.history ? 1 : 0);
  };
  const rules: Record<Pillar["key"], string> = {
    revenue: t("asset:fundamentals.pillars.rules.steady", { drop: percent(MAX_YEARLY_DROP) }),
    netIncome: t("asset:fundamentals.pillars.rules.steady", { drop: percent(MAX_YEARLY_DROP) }),
    returnOnEquity: t("asset:fundamentals.pillars.rules.atLeast", {
      value: percent(MIN_RETURN_ON_EQUITY),
    }),
    netMargin: t("asset:fundamentals.pillars.rules.atLeast", { value: percent(MIN_NET_MARGIN) }),
    netDebtToEbitda: t("asset:fundamentals.pillars.rules.atMost", {
      value: `${MAX_NET_DEBT_TO_EBITDA}x`,
    }),
  };

  return (
    <section className="space-y-3">
      <h3 className="text-base font-semibold">
        {t("asset:fundamentals.pillars.title", { passed, total: pillars.length })}
      </h3>
      <ul className="grid grid-cols-2 gap-2 md:grid-cols-5">
        {pillars.map((pillar) => {
          const Icon =
            pillar.status === "pass"
              ? Icons.CheckCircle
              : pillar.status === "fail"
                ? Icons.XCircle
                : Icons.HelpCircle;
          return (
            <li key={pillar.key} className={cn("rounded-lg border p-3", TONE[pillar.status])}>
              <div className="flex items-start justify-between gap-1">
                <span className="text-sm font-medium">
                  {t(`asset:fundamentals.columns.${pillar.key}`)}
                </span>
                <Icon
                  className="size-4 shrink-0"
                  aria-label={t(`asset:fundamentals.pillars.status.${pillar.status}`)}
                />
              </div>
              <p className="my-1 text-2xl font-semibold tabular-nums">{shown(pillar)}</p>
              {pillar.history && <Bars values={pillar.history} />}
              <p className="text-muted-foreground mt-1 text-xs">{rules[pillar.key]}</p>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
