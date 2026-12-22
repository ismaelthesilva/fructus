import { invoke } from "./platform";

export type AccountPlan = "free" | "pro";

export interface FructusAccountStatus {
  /** Whether this build or server points at an accounts service. */
  configured: boolean;
  email: string | null;
  plan: AccountPlan;
  currentPeriodEnd: string | null;
  cancelAtPeriodEnd: boolean;
  /** The service did not confirm the plan in this call. */
  stale: boolean;
}

export type FructusAccountRequest =
  | { action: "status" | "refresh" | "logout" | "portal" }
  | { action: "register" | "login"; email: string; password: string; language: string }
  | { action: "verify_email"; email: string; password: string; code: string }
  | { action: "resend_code" | "forgot_password"; email: string; language: string }
  | { action: "reset_password"; email: string; code: string; password: string }
  | { action: "checkout"; interval: "monthly" | "annual" }
  | { action: "delete_account"; password: string };

export interface FructusAccountResponse {
  status: FructusAccountStatus;
  url?: string;
  error?: string;
}

export const fructusAccount = (request: FructusAccountRequest) =>
  invoke<FructusAccountResponse>("fructus_account", { request });
