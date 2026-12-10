/**
 * Fork: the web build can be served from a subpath (VITE_BASE_PATH=/fructus/).
 * BASE_URL is "/" unless that variable is set, so upstream behaviour is unchanged.
 */
const BASE = (import.meta.env.BASE_URL || "/").replace(/\/+$/, "");

/** Prefix an absolute app path ("/api/v1/x", "/logo.png") with the deployment base. */
export function appUrl(path: string): string {
  return `${BASE}${path}`;
}
