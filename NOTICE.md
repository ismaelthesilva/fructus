# Notice

**Fructus** is a modified fork of **Wealthfolio**
(<https://github.com/wealthfolio/wealthfolio>, <https://wealthfolio.app>),
licensed under the GNU Affero General Public License v3.0 (see
[LICENSE](LICENSE)).

Fructus is not affiliated with or endorsed by the Wealthfolio project.
Wealthfolio is a trademark of Teymz Inc.; see [TRADEMARKS.md](TRADEMARKS.md).
All copyright and authorship notices of the original project are kept.

Source code of this version: <https://github.com/ismaelthesilva/fructus>
(AGPL-3.0 §13: users who interact with Fructus over a network can obtain the
corresponding source from this address; the About page links to it as well).

## Modifications (AGPL-3.0 §5a)

Changes made to the upstream code, 10 December 2026, by Ismael Silva:

- Product name changed from Wealthfolio to Fructus in the interface,
  translations, window titles, web manifest, Docker and desktop metadata
  (`scripts/rebrand.mjs`).
- Tauri bundle identifier changed to `com.ismaelsilva.fructus`; Docker image,
  container, volume and default database file renamed.
- In-app updater disabled (Tauri and web): no request is made to upstream
  release feeds.
- The upstream Wealthfolio Connect cloud service is hidden behind the build flag
  `VITE_ENABLE_CONNECT` (default off). Its code is kept to ease merging upstream
  changes.
- Optional hosting under a subpath through `VITE_BASE_PATH` (default `/`).
- About page: source-code link, licence notice and attribution to Wealthfolio.
- Release, signing and publishing workflows are restricted to the Fructus
  repository; upstream funding file removed; contributor agreement rewritten (no
  rights assigned).
- Wealthfolio artwork replaced by the Fructus brand assets, which are © Ismael
  Silva and are not licensed under the AGPL (see [BRANDING.md](BRANDING.md)).

Internal identifiers (Rust crate names `wealthfolio-*`, npm scope
`@wealthfolio/*`, `WF_*` environment variables) are intentionally unchanged.
