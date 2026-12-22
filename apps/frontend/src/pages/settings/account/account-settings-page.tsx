import { zodResolver } from "@hookform/resolvers/zod";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { useTranslation } from "react-i18next";
import { z } from "zod";

import {
  openUrlInBrowser,
  type FructusAccountRequest,
  type FructusAccountStatus,
} from "@/adapters";
import { useFructusAccount, useFructusAccountAction } from "@/hooks/use-fructus-account";
import { usePlatform } from "@/hooks/use-platform";
import { useDateFormatting, Separator } from "@wealthfolio/ui";
import { Button } from "@wealthfolio/ui/components/ui/button";
import { Card, CardContent } from "@wealthfolio/ui/components/ui/card";
import { Input } from "@wealthfolio/ui/components/ui/input";
import { Label } from "@wealthfolio/ui/components/ui/label";
import { SettingsHeader } from "../settings-header";

type Step = "login" | "register" | "verify" | "forgot" | "reset";

const FIELDS: Record<Step, ("email" | "password" | "code")[]> = {
  login: ["email", "password"],
  register: ["email", "password"],
  verify: ["code"],
  forgot: ["email"],
  reset: ["code", "password"],
};

function schemaFor(step: Step) {
  const has = (field: "email" | "password" | "code") => FIELDS[step].includes(field);
  // Signing in accepts any password; choosing one asks for at least ten characters.
  const password = step === "login" ? z.string().min(1) : z.string().min(10).max(72);
  return z.object({
    email: has("email") ? z.email() : z.string(),
    password: has("password") ? password : z.string(),
    code: has("code") ? z.string().regex(/^\d{6}$/) : z.string(),
  });
}

type Values = z.infer<ReturnType<typeof schemaFor>>;

function useErrorText() {
  const { t } = useTranslation();
  return (code: string | undefined) =>
    code
      ? t(`settings:fructusAccount.errors.${code}`, {
          defaultValue: t("settings:fructusAccount.errors.request_failed"),
        })
      : null;
}

function SignInCard() {
  const { t, i18n } = useTranslation();
  const errorText = useErrorText();
  const action = useFructusAccountAction();
  const [step, setStep] = useState<Step>("login");
  const [error, setError] = useState<string | null>(null);
  const {
    register,
    handleSubmit,
    getValues,
    resetField,
    formState: { errors },
  } = useForm<Values>({
    resolver: zodResolver(schemaFor(step)),
    defaultValues: { email: "", password: "", code: "" },
  });
  const language = i18n.language.startsWith("pt") ? "pt" : "en";

  const goTo = (next: Step) => {
    setError(null);
    resetField("code");
    if (next === "reset") resetField("password");
    setStep(next);
  };

  const submit = async ({ email, password, code }: Values) => {
    setError(null);
    const request: FructusAccountRequest =
      step === "login" || step === "register"
        ? { action: step, email, password, language }
        : step === "verify"
          ? { action: "verify_email", email, password, code }
          : step === "forgot"
            ? { action: "forgot_password", email, language }
            : { action: "reset_password", email, password, code };
    const response = await action.mutateAsync(request).catch(() => null);
    if (!response) return setError(errorText("request_failed"));
    if (response.error === "email_not_verified") return goTo("verify");
    if (response.error) return setError(errorText(response.error));
    if (step === "register") goTo("verify");
    if (step === "forgot") goTo("reset");
  };

  return (
    <Card>
      <CardContent className="max-w-sm space-y-4 pt-6">
        <h3 className="font-semibold">{t(`settings:fructusAccount.steps.${step}`)}</h3>
        {(step === "verify" || step === "reset") && (
          <p className="text-muted-foreground text-sm">
            {t("settings:fructusAccount.code_sent", { email: getValues("email") })}
          </p>
        )}
        <form onSubmit={handleSubmit(submit)} className="space-y-3" noValidate>
          {FIELDS[step].map((field) => (
            <div key={field} className="space-y-1.5">
              <Label htmlFor={`account-${field}`}>{t(`settings:fructusAccount.${field}`)}</Label>
              <Input
                id={`account-${field}`}
                type={field === "code" ? "text" : field}
                inputMode={field === "code" ? "numeric" : undefined}
                autoComplete={
                  field === "email"
                    ? "email"
                    : field === "code"
                      ? "one-time-code"
                      : step === "login"
                        ? "current-password"
                        : "new-password"
                }
                aria-invalid={!!errors[field]}
                {...register(field)}
              />
              {errors[field] && (
                <p className="text-destructive text-xs">
                  {t(`settings:fructusAccount.invalid.${field}`)}
                </p>
              )}
            </div>
          ))}
          {error && (
            <p role="alert" className="text-destructive text-sm">
              {error}
            </p>
          )}
          <Button type="submit" className="w-full" disabled={action.isPending}>
            {t(`settings:fructusAccount.submit.${step}`)}
          </Button>
        </form>
        <div className="flex flex-wrap justify-between gap-2">
          {step === "login" ? (
            <>
              <Button variant="link" className="px-0" onClick={() => goTo("register")}>
                {t("settings:fructusAccount.steps.register")}
              </Button>
              <Button variant="link" className="px-0" onClick={() => goTo("forgot")}>
                {t("settings:fructusAccount.steps.forgot")}
              </Button>
            </>
          ) : (
            <Button variant="link" className="px-0" onClick={() => goTo("login")}>
              {t("settings:fructusAccount.steps.login")}
            </Button>
          )}
          {step === "verify" && (
            <Button
              variant="link"
              className="px-0"
              onClick={() =>
                action.mutate({ action: "resend_code", email: getValues("email"), language })
              }
            >
              {t("settings:fructusAccount.resend")}
            </Button>
          )}
        </div>
      </CardContent>
    </Card>
  );
}

function PlanCard({ status }: { status: FructusAccountStatus }) {
  const { t } = useTranslation();
  const { formatDate } = useDateFormatting();
  const errorText = useErrorText();
  const action = useFructusAccountAction();
  // The App Store rules out selling a subscription from inside the iOS app.
  const { isIOS } = usePlatform();
  const [error, setError] = useState<string | null>(null);
  const [password, setPassword] = useState("");
  const [deleting, setDeleting] = useState(false);
  const isPro = status.plan === "pro";

  const run = async (request: FructusAccountRequest) => {
    setError(null);
    const response = await action.mutateAsync(request).catch(() => null);
    if (!response || response.error) {
      return setError(errorText(response?.error ?? "request_failed"));
    }
    if (response.url) await openUrlInBrowser(response.url);
  };

  return (
    <Card>
      <CardContent className="space-y-4 pt-6">
        <div>
          <p className="text-muted-foreground text-sm">{status.email}</p>
          <p className="text-xl font-bold">{isPro ? "Fructus Pro" : "Fructus Free"}</p>
          {isPro && status.currentPeriodEnd && (
            <p className="text-muted-foreground text-sm">
              {t(`settings:fructusAccount.${status.cancelAtPeriodEnd ? "ends_on" : "renews_on"}`, {
                date: formatDate(new Date(status.currentPeriodEnd)),
              })}
            </p>
          )}
          {status.stale && (
            <p className="text-warning text-sm">{t("settings:fructusAccount.stale")}</p>
          )}
        </div>

        {!isIOS && (
          <div className="flex flex-wrap gap-2">
            {isPro ? (
              <Button onClick={() => run({ action: "portal" })} disabled={action.isPending}>
                {t("settings:fructusAccount.manage")}
              </Button>
            ) : (
              <>
                <Button
                  onClick={() => run({ action: "checkout", interval: "monthly" })}
                  disabled={action.isPending}
                >
                  {t("settings:fructusAccount.subscribe_monthly")}
                </Button>
                <Button
                  variant="outline"
                  onClick={() => run({ action: "checkout", interval: "annual" })}
                  disabled={action.isPending}
                >
                  {t("settings:fructusAccount.subscribe_annual")}
                </Button>
              </>
            )}
          </div>
        )}

        <div className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={() => run({ action: "refresh" })}>
            {t("settings:fructusAccount.refresh")}
          </Button>
          <Button variant="outline" onClick={() => run({ action: "logout" })}>
            {t("settings:fructusAccount.logout")}
          </Button>
          <Button variant="ghost" className="text-destructive" onClick={() => setDeleting(true)}>
            {t("settings:fructusAccount.delete")}
          </Button>
        </div>

        {deleting && (
          <form
            className="max-w-sm space-y-2 rounded-md border p-3"
            onSubmit={(event) => {
              event.preventDefault();
              void run({ action: "delete_account", password });
            }}
          >
            <p className="text-sm">{t("settings:fructusAccount.delete_warning")}</p>
            <Label htmlFor="account-delete-password">{t("settings:fructusAccount.password")}</Label>
            <Input
              id="account-delete-password"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              required
            />
            <div className="flex gap-2">
              <Button type="submit" variant="destructive" disabled={!password || action.isPending}>
                {t("settings:fructusAccount.delete")}
              </Button>
              <Button type="button" variant="outline" onClick={() => setDeleting(false)}>
                {t("common:cancel")}
              </Button>
            </div>
          </form>
        )}

        {error && (
          <p role="alert" className="text-destructive text-sm">
            {error}
          </p>
        )}
      </CardContent>
    </Card>
  );
}

export default function AccountSettingsPage() {
  const { t } = useTranslation();
  const status = useFructusAccount().data?.status;

  return (
    <div className="space-y-6">
      <SettingsHeader
        heading={t("settings:fructusAccount.title")}
        text={t("settings:fructusAccount.subtitle")}
      />
      <Separator />
      {!status ? null : !status.configured ? (
        <p className="text-muted-foreground text-sm">
          {t("settings:fructusAccount.not_configured")}
        </p>
      ) : status.email ? (
        <PlanCard status={status} />
      ) : (
        <SignInCard />
      )}
    </div>
  );
}
