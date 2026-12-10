#!/usr/bin/env node
// Fork-only: swaps the visible product name "Wealthfolio" for "Fructus".
// Covers locale values, user-visible strings in TS/TSX/Rust sources (comment
// lines are skipped), HTML/manifest/Tauri metadata and the AI system prompt.
// Idempotent. Re-run after merging upstream so new strings get rebranded:
//   node scripts/rebrand.mjs          apply
//   node scripts/rebrand.mjs --check  exit 1 if anything is still un-branded
//
// Deliberately NOT touched, so upstream links, data and updates keep working:
// identifiers (WealthfolioConnect*, wealthfolio-theme keys), imports/packages,
// crate names, WF_* variables, URLs, and the upstream cloud service name
// "Wealthfolio Connect". Docs and attribution files are edited by hand.
import { readdirSync, readFileSync, writeFileSync, statSync } from "node:fs";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const BRAND = "Fructus";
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

// Source files: rewrite every line except comment lines, so doc comments stay
// identical to upstream and merges stay clean.
function swapCode(text) {
  return text
    .split("\n")
    .map((line) => (/^\s*(\/\/|\/\*|\*|#)/.test(line) ? line : swap(line)))
    .join("\n");
}

// Markdown docs: same swap, except attribution lines that must keep the upstream name.
const KEEP = /Teymz|Based on|affiliated|modified fork|trademark/i;
function swapDoc(text) {
  return text
    .split("\n")
    .map((line) => (KEEP.test(line) ? line : swap(line)))
    .join("\n");
}

const jobs = [];
const SKIP_DIRS = new Set([
  "node_modules",
  "target",
  "dist",
  ".git",
  "locales",
  "wealthfolio-connect",
]);
function walk(dir, test, fn) {
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name) && fn !== swapJsonValues) continue;
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, test, fn);
    else if (test(p)) jobs.push([p, fn]);
  }
}
walk(join(root, "apps/frontend/src/i18n/locales"), (p) => p.endsWith(".json"), swapJsonValues);
const isCode = (p) => /\.(tsx?|rs|txt)$/.test(p);
for (const d of [
  "apps/frontend/src",
  "apps/server/src",
  "apps/server/tests",
  "apps/tauri/src",
  "e2e",
  "packages/addon-sdk/src",
])
  walk(join(root, d), isCode, swapCode);
for (const c of readdirSync(join(root, "crates"))) {
  const src = join(root, "crates", c, "src");
  try {
    walk(src, isCode, swapCode);
  } catch {}
}
for (const f of [
  "README.md",
  "ROADMAP.md",
  "CONTRIBUTING.md",
  "AGENTS.md",
  "packaging/server-prebuild/README.md",
])
  jobs.push([join(root, f), swapDoc]);
walk(join(root, "docs"), (p) => p.endsWith(".md"), swapDoc);
for (const f of ["packages/addon-dev-tools/cli.js", "packages/addon-dev-tools/scaffold.js"])
  jobs.push([join(root, f), swapCode]);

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
jobs.push([join(root, "apps/tauri/tauri.dev.conf.json"), swap]);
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
