#!/usr/bin/env node
// Fork-only: swaps the visible product name "Wealthfolio" for "Frustus".
// Idempotent. Re-run after merging upstream so new strings get rebranded:
//   node scripts/rebrand.mjs          apply
//   node scripts/rebrand.mjs --check  exit 1 if anything is still un-branded
//
// Deliberately NOT touched, so upstream links, data and updates keep working:
// identifiers (WealthfolioConnect*, wealthfolio-theme keys), imports/packages,
// URLs and the wealthfolio:// scheme, the Tauri bundle identifier, and the
// upstream cloud service name "Wealthfolio Connect".
import { readdirSync, readFileSync, writeFileSync, statSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const BRAND = "Frustus";
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const check = process.argv.includes("--check");

// A standalone "Wealthfolio" word: not part of an identifier, path, URL or
// package, and not the upstream "Wealthfolio Connect" service.
const WORD = /(?<![\w@/.-])Wealthfolio(?![\w-]|\.app| Connect)/g;
const swap = (text) => text.replace(WORD, BRAND);

// JSON locale files: only rewrite the value side of each line, never the keys.
function swapJsonValues(text) {
  return text
    .split("\n")
    .map((line) => {
      const i = line.indexOf('": ');
      return i === -1 ? swap(line) : line.slice(0, i + 3) + swap(line.slice(i + 3));
    })
    .join("\n");
}

const jobs = [];
function walk(dir, test) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, test);
    else if (test(p)) jobs.push([p, swapJsonValues]);
  }
}
walk(join(root, "apps/frontend/src/i18n/locales"), (p) => p.endsWith(".json"));

// <title>, PWA manifest, desktop product name and window title, logo alt text.
jobs.push([
  join(root, "apps/frontend/index.html"),
  (t) => t.replace(/<title>Wealthfolio<\/title>/, `<title>${BRAND}</title>`),
]);
jobs.push([
  join(root, "apps/frontend/public/manifest.json"),
  (t) => t.replace(/("(?:name|short_name)":\s*)"Wealthfolio"/g, `$1"${BRAND}"`),
]);
jobs.push([
  join(root, "apps/tauri/tauri.conf.json"),
  (t) => t.replace(/("(?:productName|title)":\s*)"Wealthfolio"/g, `$1"${BRAND}"`),
]);
for (const f of [
  "apps/frontend/src/features/database-recovery/native-database-gate.tsx",
  "apps/frontend/src/features/wealthfolio-connect/components/connect-empty-state.tsx",
  "apps/frontend/src/components/startup-screen.tsx",
  "apps/frontend/src/pages/onboarding/onboarding-page.tsx",
]) {
  jobs.push([join(root, f), (t) => t.replace(/alt="Wealthfolio"/g, `alt="${BRAND}"`)]);
}

let changed = 0;
for (const [file, fn] of jobs) {
  const before = readFileSync(file, "utf8");
  const after = fn(before);
  if (after === before) continue;
  changed++;
  console.log(`${check ? "needs rebrand" : "rebranded"}: ${file.slice(root.length + 1)}`);
  if (!check) writeFileSync(file, after);
}
console.log(changed ? `${changed} file(s)` : "already rebranded");
process.exit(check && changed ? 1 : 0);
