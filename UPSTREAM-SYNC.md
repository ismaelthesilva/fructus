# Keeping Fructus in sync with upstream Wealthfolio

Fructus keeps the upstream git history so `upstream/main` can be merged.

## Update flow

```bash
git fetch upstream
git switch -c sync/upstream-$(date +%F)
git merge upstream/main          # resolve conflicts
node scripts/rebrand.mjs         # re-apply the visible rebrand (idempotent)
node scripts/rebrand.mjs --check # must exit 0
pnpm install
pnpm check
pnpm test
cargo check --workspace
```

`scripts/rebrand.mjs` rewrites the standalone word "Wealthfolio" in locale
values, user-visible strings of TS/TSX/Rust sources (comment lines are skipped),
docs and metadata. It never touches identifiers, crate names, package scopes,
URLs or the upstream service name "Wealthfolio Connect".

After a merge also re-check by hand:

- `.github/workflows/*`: keep the
  `github.repository == 'ismaelthesilva/fructus'` guards and the
  `ghcr.io/ismaelthesilva/fructus` image names.
- `apps/tauri/tauri.conf.json`: identifier, empty updater `endpoints`, no
  `createUpdaterArtifacts`, CSP without upstream hosts.
- `UPDATES_ENABLED` (`apps/tauri/src/updater.rs`) and `UPDATE_CHECKS_ENABLED`
  (`apps/server/src/api/settings.rs`) stay `false`.
- Connect entry points stay behind `CONNECT_UI_ENABLED`
  (`apps/frontend/src/lib/connect-config.ts`).
- New absolute URLs in the web frontend (`fetch("/api/...")`, `src="/logo.png"`)
  go through `appUrl()`.

## Intentionally NOT renamed

- Rust crates `wealthfolio-*` and the `wealthfolio-server` binary, npm scope
  `@wealthfolio/*` (private workspace packages), `WF_*` environment variables,
  theme/localStorage keys, imports.
- URL scheme `wealthfolio://` (only used by the hidden Connect login callback;
  the scheme is spread over Rust, frontend, Tauri and mobile config).
- Tauri `mainBinaryName` (`Wealthfolio`) and the generated Apple/Android project
  names (`wealthfolio-app`), `linux/wealthfolio.desktop`.
- Third-party ticker logos in `apps/frontend/public/ticker-logos/`.
- `TRADEMARKS.md`, `LICENSE`: upstream documents, kept as is.
- Links to upstream concept docs inside the UI (`wealthfolio.app/docs/...`) and
  the addon store (`wealthfolio.app/api/addons`).

## Pending

- Final Fructus logo and icons. The web logos in `apps/frontend/public/`
  (`logo*.png`, `app-icon*.png`, `apple-touch-icon.png`, `splashscreen.png`)
  already show a provisional Fructus "F". Still Wealthfolio artwork and to be
  replaced before any public release: `apps/tauri/icons/` (desktop/mobile bundle
  icons, including `AppIcon.icon` and the Android/iOS sets). Review
  `apps/frontend/public/screenshot.webp` (new Fructus mockup with garbled text,
  not part of the rebrand commit). Re-check `apps/frontend/public/wf-vector2.png` too.
- Apple signing identity and team in `tauri.conf.json`/`Entitlements.plist`
  still name upstream's team.
