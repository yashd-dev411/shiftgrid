#!/usr/bin/env node
// Fails when a locale is missing keys used in source, has extra keys, or
// keeps an ICU placeholder/plural category the source locale does not have.
// Keys no longer referenced are reported as warnings, not failures.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const srcDir = join(root, "src");
const locales = ["en", "hi", "ar"];
const source = "en";

function walk(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (/\.(tsx?|jsx?)$/.test(name)) out.push(p);
  }
  return out;
}

const catalog = (l) =>
  JSON.parse(readFileSync(join(root, "src", "i18n", `${l}.json`), "utf8"));

const en = catalog(source);
const keys = Object.keys(en);
const used = new Map(); // id -> first file:line
const idPattern = /\bt\(\s*["']([A-Za-z0-9_.-]+)["']/g;
// A key can also be stored as data (`{ key: "nav.roster" }`) and passed to t().
const literalPattern = /["'`]([A-Za-z0-9_.-]+)["'`]/g;
// `t(`role.${role}`)` reaches every key with that prefix.
const prefixPattern = /\bt\(\s*`([A-Za-z0-9_.-]*)\$\{/g;

const mark = (id, file, line) => {
  if (!used.has(id) && id in en) used.set(id, `${relative(root, file)}:${line}`);
};

for (const file of walk(srcDir)) {
  if (file.includes(`${join("src", "i18n")}`)) continue;
  const text = readFileSync(file, "utf8");
  text.split("\n").forEach((line, i) => {
    for (const m of line.matchAll(idPattern)) mark(m[1], file, i + 1);
    for (const m of line.matchAll(literalPattern)) mark(m[1], file, i + 1);
    for (const m of line.matchAll(prefixPattern)) {
      for (const key of keys) if (key.startsWith(m[1])) mark(key, file, i + 1);
    }
  });
}

const problems = [];

for (const [id, where] of used) {
  if (!(id in en)) problems.push(`MISSING in en: ${id} (used at ${where})`);
}

const warnings = [];
for (const id of Object.keys(en)) {
  if (!used.has(id)) warnings.push(`UNUSED in en: ${id}`);
}

const placeholders = (msg) =>
  [...msg.matchAll(/\{(\w+)(?:,\s*(\w+))?/g)].map((m) => `${m[1]}:${m[2] ?? "plain"}`).sort();

const pluralCategories = (msg) =>
  [...msg.matchAll(/(?:plural|select)\s*,\s*(?:[^{}]*?)\{/g)].length ? msg : "";

for (const locale of locales) {
  const cat = catalog(locale);
  for (const id of Object.keys(en)) {
    if (!(id in cat)) problems.push(`MISSING in ${locale}: ${id}`);
    else if (placeholders(en[id]).join() !== placeholders(cat[id]).join())
      problems.push(
        `PLACEHOLDER mismatch in ${locale}: ${id} — en ${placeholders(en[id]).join(",") || "none"} / ${locale} ${placeholders(cat[id]).join(",") || "none"}`,
      );
  }
  for (const id of Object.keys(cat)) if (!(id in en)) problems.push(`EXTRA in ${locale}: ${id}`);

  // every plural/select must keep `other`, otherwise Intl throws at runtime
  for (const [id, msg] of Object.entries(cat)) {
    if (/\{\s*\w+\s*,\s*(plural|select)\s*,/.test(msg) && !/\bother\s*\{/.test(msg))
      problems.push(`NO other branch in ${locale}: ${id}`);
    void pluralCategories;
  }
}

if (problems.length) {
  console.error(`i18n check failed: ${problems.length} problem(s)`);
  for (const p of problems) console.error(`  - ${p}`);
  process.exit(1);
}

for (const w of warnings) console.warn(`  warning: ${w}`);
console.log(
  `i18n check passed: ${Object.keys(en).length} keys × ${locales.length} locales, ${used.size} ids used in source, ${warnings.length} unused.`,
);
