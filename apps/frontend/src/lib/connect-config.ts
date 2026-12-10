import connectDefaults from "../../../../config/connect.defaults.json";

export const CONNECT_OAUTH_CALLBACK_URL =
  (import.meta.env.CONNECT_OAUTH_CALLBACK_URL as string) || connectDefaults.oauthCallbackUrl;

/**
 * Fork build flag: the upstream Wealthfolio Connect cloud service is hidden unless
 * the build sets VITE_ENABLE_CONNECT=true. Every Connect entry point checks this.
 */
export const CONNECT_UI_ENABLED = import.meta.env.VITE_ENABLE_CONNECT === "true";

/**
 * Wealthfolio Connect feature flag.
 *
 * The Connect module (auth, broker sync, cloud API) is optional.
 * When these environment variables are not set, the app runs fully offline
 * with no Connect-related UI or initialization.
 */
export const CONNECT_ENABLED =
  CONNECT_UI_ENABLED &&
  Boolean(import.meta.env.CONNECT_AUTH_URL && import.meta.env.CONNECT_AUTH_PUBLISHABLE_KEY);
