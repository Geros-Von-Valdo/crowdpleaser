#!/usr/bin/env node
// Confere se pt-BR, en e fr têm as mesmas chaves e os mesmos {placeholders}.
// Sem dependências: os arquivos de locale são um `export default { ... }` com literais simples.
// Uso: npm run check:i18n  (sai com código 1 se achar diferença)
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const dir = join(dirname(fileURLToPath(import.meta.url)), "..", "src", "i18n");
const LOCALES = ["pt-BR", "en", "fr"];
const BASE = LOCALES[0];

function load(name) {
  const src = readFileSync(join(dir, `${name}.ts`), "utf8");
  const body = src
    .replace(/^\s*export\s+default\s+/m, "")
    .replace(/\}\s*(as\s+const|satisfies\s+[\w.<>[\], ]+)?\s*;?\s*$/, "}");
  return new Function(`"use strict"; return (${body});`)();
}

function flatten(obj, prefix = "", out = new Map()) {
  for (const [k, v] of Object.entries(obj)) {
    const key = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === "object" && !Array.isArray(v)) flatten(v, key, out);
    else out.set(key, String(v));
  }
  return out;
}

const placeholders = (s) => [...new Set([...s.matchAll(/\{\s*([\w.]+)\s*\}/g)].map((m) => m[1]))].sort().join(",");

const maps = Object.fromEntries(LOCALES.map((l) => [l, flatten(load(l))]));
const problems = [];
const base = maps[BASE];
for (const loc of LOCALES.slice(1)) {
  const m = maps[loc];
  for (const k of base.keys()) if (!m.has(k)) problems.push(`${loc}: falta ${k}`);
  for (const k of m.keys()) if (!base.has(k)) problems.push(`${loc}: sobra ${k} (não existe em ${BASE})`);
  for (const [k, v] of base) {
    if (!m.has(k)) continue;
    const a = placeholders(v);
    const b = placeholders(m.get(k));
    if (a !== b) problems.push(`${loc}: ${k} usa {${b}} mas ${BASE} usa {${a}}`);
  }
}

if (problems.length) {
  console.error(`i18n: ${problems.length} problema(s)\n  ` + problems.join("\n  "));
  process.exit(1);
}
console.log(`i18n ok: ${base.size} chaves em ${LOCALES.join(", ")}`);
