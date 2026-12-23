import { isWeb } from "@/adapters";
import { useAuth } from "@/context/auth-context";
import { ProfileMenu } from "@/features/profiles/profile-menu";
import { appUrl } from "@/lib/base-path";
import { CONNECT_UI_ENABLED } from "@/lib/connect-config";
import { isAppleDevice } from "@/lib/device-utils";
import { cn } from "@/lib/utils";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@wealthfolio/ui";
import { Button } from "@wealthfolio/ui/components/ui/button";
import { buttonVariants } from "@wealthfolio/ui/components/ui/button-variants";
import { Icons } from "@wealthfolio/ui/components/ui/icons";
import { useTranslation } from "react-i18next";
import { Link, useLocation } from "react-router-dom";
import { isPathActive, type NavigationProps } from "./app-navigation";
import { ConnectNavItem } from "./connect-nav-item";
import { resolveNavigationIcon } from "./navigation-icons";

interface TopNavigationBarProps {
  navigation: NavigationProps;
  /** Leaves room for the macOS window buttons, which float over the top-left corner. */
  hasTrafficLights?: boolean;
}

const modKey = isAppleDevice() ? "⌘" : "Ctrl";

/** The search field opens the app launcher through its keyboard shortcut. */
function openSearch() {
  document.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "k",
      code: "KeyK",
      metaKey: true,
      ctrlKey: true,
      bubbles: true,
      cancelable: true,
    }),
  );
}

export function TopNavigationBar({ navigation, hasTrafficLights }: TopNavigationBarProps) {
  const { t } = useTranslation();
  const { pathname } = useLocation();
  const { logout, requiresAuth } = useAuth();
  const addonMenuItems = navigation.addonMenuItems ?? navigation.addons ?? [];
  const links = [...navigation.primary, ...(navigation.pinnedAddons ?? [])];

  return (
    <header
      data-tauri-drag-region="true"
      className={cn(
        "scan-hide-target bg-sidebar border-sidebar-border flex h-16 shrink-0 items-center gap-3 border-b px-4",
        // The window buttons stay on the physical left, so this padding is physical too.
        hasTrafficLights && "ltr:pl-20 rtl:pl-20",
      )}
    >
      <Link to="/" aria-label={t("common:app_name")} className="shrink-0">
        {/* The Fructus "F" is not symmetric, so it is never mirrored. */}
        <img className="size-9 rounded-lg" aria-hidden="true" src={appUrl("/logo.png")} />
      </Link>

      <button
        type="button"
        onClick={openSearch}
        title={t("common:layout.search_shortcut", { shortcut: `${modKey}+K` })}
        aria-label={t("common:layout.search")}
        className="border-input bg-background text-muted-foreground hover:border-ring focus-visible:ring-ring flex size-10 shrink-0 items-center justify-center gap-2 rounded-xl border text-sm transition-colors outline-none focus-visible:ring-2 xl:w-64 xl:justify-start xl:px-3"
      >
        <Icons.Search2 className="size-4 shrink-0" />
        <span className="hidden flex-1 truncate text-start xl:block">
          {t("common:layout.search")}
        </span>
        <kbd className="text-2xs hidden font-mono xl:block">{modKey} K</kbd>
      </button>

      <nav
        aria-label={t("common:layout.primary_navigation")}
        className="scrollbar-hide flex min-w-0 flex-1 items-center gap-1 overflow-x-auto"
      >
        {links.map((item) => {
          const isActive = isPathActive(pathname, item.href);
          return (
            <Link
              key={item.id ?? item.href}
              to={item.href}
              title={item.title}
              aria-label={item.title}
              aria-current={isActive ? "page" : undefined}
              className={cn(
                "focus-visible:ring-ring flex h-10 shrink-0 items-center gap-2 rounded-xl px-3 text-sm font-semibold transition-colors outline-none focus-visible:ring-2",
                isActive
                  ? "bg-sidebar-accent text-sidebar-accent-foreground"
                  : "text-sidebar-foreground hover:bg-muted",
              )}
            >
              <span aria-hidden="true" className="lg:hidden">
                {resolveNavigationIcon(item.icon, "size-5")}
              </span>
              <span className="hidden whitespace-nowrap lg:inline">{item.title}</span>
            </Link>
          );
        })}

        {addonMenuItems.length > 0 && (
          <DropdownMenu>
            <DropdownMenuTrigger
              render={<Button type="button" variant="ghost" className="shrink-0 font-semibold" />}
            >
              {t("common:addons")}
              <Icons.ChevronDown className="ms-1 size-4" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-max min-w-56">
              {addonMenuItems.map((item) => (
                <DropdownMenuItem
                  key={item.id ?? item.href}
                  className="h-11 gap-3"
                  render={<Link to={item.href} />}
                >
                  {resolveNavigationIcon(item.icon, "size-5")}
                  {item.title}
                </DropdownMenuItem>
              ))}
            </DropdownMenuContent>
          </DropdownMenu>
        )}
      </nav>

      <div className="flex shrink-0 items-center gap-1">
        {CONNECT_UI_ENABLED && <ConnectNavItem collapsed />}
        {navigation.secondary?.map((item) => (
          <Link
            key={item.href}
            to={item.href}
            title={item.title}
            aria-label={item.title}
            aria-current={isPathActive(pathname, item.href) ? "page" : undefined}
            className={buttonVariants({ variant: "ghost", size: "icon" })}
          >
            {resolveNavigationIcon(item.icon, "size-5")}
          </Link>
        ))}
        {isWeb && requiresAuth && (
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={logout}
            title={t("common:layout.logout")}
            aria-label={t("common:layout.logout")}
          >
            <Icons.LogOut className="size-5" />
          </Button>
        )}
        <ProfileMenu collapsed />
      </div>
    </header>
  );
}
