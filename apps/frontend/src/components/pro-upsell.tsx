import { useTranslation } from "react-i18next";
import { Link } from "react-router-dom";

import { buttonVariants } from "@wealthfolio/ui/components/ui/button-variants";
import { Icons } from "@wealthfolio/ui/components/ui/icons";

/** Shown in place of a feature the Free plan does not include. */
export function ProUpsell() {
  const { t } = useTranslation();
  return (
    <div className="flex h-full flex-col items-center justify-center gap-3 p-8 text-center">
      <Icons.Lock className="text-muted-foreground size-8" />
      <p className="max-w-sm text-sm">{t("settings:fructusAccount.pro_feature")}</p>
      <Link to="/settings/account" className={buttonVariants()}>
        {t("settings:fructusAccount.view_plan")}
      </Link>
    </div>
  );
}
