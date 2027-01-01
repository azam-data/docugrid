#!/usr/bin/env node
// Writes THIRD-PARTY-NOTICES.txt for the portable Windows package: the
// licence of every Rust crate built into the shipped programs, the editor's
// JavaScript libraries, DuckDB, the fonts and the patched Typst parts.
//
//   node scripts/third-party-notices.mjs [out-file]
//
// Rust crates come from `cargo metadata` for the Windows target, following
// only normal (shipped) dependencies of the four programs in the package.
// Each crate's own LICENSE / COPYING / NOTICE files are copied in; identical
// texts are printed once with every crate that uses them. A crate that
// ships no licence file is listed with its licence name, and the run fails
// if a crate has no licence at all.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const out = process.argv[2] ?? join(root, 'THIRD-PARTY-NOTICES.txt');
const SHIPPED = ['docugrid-desktop', 'dgd-dataworker', 'docugrid-renderworker', 'signback-cli'];
const LICENCE_FILE = /^(licen[cs]e|copying|notice|unlicense)([-._].*)?$/i;

const meta = JSON.parse(
  execFileSync(
    'cargo',
    ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc'],
    { cwd: root, maxBuffer: 256 * 1024 * 1024, encoding: 'utf8' },
  ),
);
const byId = new Map(meta.packages.map((p) => [p.id, p]));
const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
const own = new Set(meta.workspace_members);

// Normal dependencies reachable from the shipped programs.
const todo = meta.packages.filter((p) => SHIPPED.includes(p.name) && own.has(p.id)).map((p) => p.id);
if (todo.length !== SHIPPED.length) throw new Error(`shipped packages not all found: ${SHIPPED}`);
const seen = new Set();
while (todo.length) {
  const id = todo.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const d of nodes.get(id)?.deps ?? []) {
    if (d.dep_kinds.some((k) => k.kind === null)) todo.push(d.pkg);
  }
}

const texts = new Map(); // hash -> { text, users: [] }
const noFile = [];
const missing = [];
const crates = [...seen]
  .map((id) => byId.get(id))
  // The empty stand-ins in vendor (DOCUGRID-PATCH.md) are DocuGrid's own.
  .filter((p) => !own.has(p.id) && !/vendor[\\/][^\\/]+-stub[\\/]/.test(p.manifest_path))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

function addText(text, user) {
  const clean = text.replace(/\r\n/g, '\n').trim();
  const h = createHash('sha256').update(clean).digest('hex');
  if (!texts.has(h)) texts.set(h, { text: clean, users: [] });
  texts.get(h).users.push(user);
}

for (const p of crates) {
  const dir = dirname(p.manifest_path);
  const label = `${p.name} ${p.version}`;
  const licence = p.license ?? (p.license_file ? 'see licence file' : null);
  if (!licence) missing.push(label);
  const files = readdirSync(dir)
    .filter((f) => LICENCE_FILE.test(f) && statSync(join(dir, f)).isFile())
    .sort();
  if (p.license_file && !files.includes(p.license_file) && existsSync(join(dir, p.license_file))) {
    files.push(p.license_file);
  }
  if (files.length === 0) noFile.push(`${label} (${licence ?? 'no licence given'})`);
  for (const f of files) addText(readFileSync(join(dir, f), 'utf8'), `${label} (${licence}) ${f}`);
}

// The editor's JavaScript libraries (production dependencies only).
const fe = join(root, 'apps/desktop/frontend');
const pkg = JSON.parse(readFileSync(join(fe, 'package.json'), 'utf8'));
const js = [];
for (const name of Object.keys(pkg.dependencies ?? {}).sort()) {
  const dir = join(fe, 'node_modules', name);
  if (!existsSync(dir)) throw new Error(`${name} not installed: run npm ci in ${relative(root, fe)}`);
  const p = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
  const label = `${name} ${p.version} (${p.license})`;
  js.push(label);
  const files = readdirSync(dir).filter((f) => LICENCE_FILE.test(f));
  if (files.length === 0) noFile.push(label);
  for (const f of files) addText(readFileSync(join(dir, f), 'utf8'), `${label} ${f}`);
}

// Files kept in this repository.
const extra = [
  ['DuckDB 1.5.4 (duckdb.dll, MIT)', 'packaging/licences/duckdb-1.5.4-LICENSE.txt'],
  ['Foxit fonts in hayro-interpret (stand-ins for the standard PDF fonts, BSD-3-Clause)', 'packaging/licences/foxit-fonts-LICENSE.txt'],
  ['typst-layout (patched copy, Apache-2.0)', 'vendor/typst-layout/LICENSE'],
  ['krilla ICC profiles (patched krilla copy)', 'vendor/krilla/icc/LICENSE'],
  ['MiTeX (LaTeX equations, Apache-2.0)', 'crates/docugrid-typeset/mitex/LICENSE'],
  ['Fonts built into the PDF engine (SIL Open Font License 1.1)', 'crates/docugrid-typeset/fonts/OFL.txt'],
  ['Fonts in the editor window (SIL Open Font License 1.1)', 'apps/desktop/ui/fonts/OFL.txt'],
];
for (const [label, file] of extra) addText(readFileSync(join(root, file), 'utf8'), label);

if (missing.length) {
  console.error(`crates with no licence at all:\n  ${missing.join('\n  ')}`);
  process.exit(1);
}

const line = '='.repeat(78);
let s = `DocuGrid third-party notices

DocuGrid itself is under the MIT licence (LICENSE). It is built with the
software listed below, each under its own licence. The full licence texts
follow the lists; each text names the parts that use it.

The spellcheck dictionaries in the dictionaries folder have their own
licences: see dictionaries/LICENSES.txt.

Rust crates (${crates.length}):
${crates.map((p) => `  ${p.name} ${p.version} (${p.license ?? p.license_file})`).join('\n')}

JavaScript libraries in the editor (${js.length}):
${js.map((l) => `  ${l}`).join('\n')}

Other parts:
${extra.map(([l]) => `  ${l}`).join('\n')}
`;
if (noFile.length) {
  s += `
These packages carry no licence file of their own; they are under the
licence named here, whose standard text is among those below:
${noFile.map((l) => `  ${l}`).join('\n')}
`;
}
for (const { text, users } of texts.values()) {
  s += `\n${line}\nUsed by:\n${users.map((u) => `  ${u}`).join('\n')}\n${line}\n\n${text}\n`;
}
writeFileSync(out, s.replace(/\n/g, '\r\n'));
console.log(
  `wrote ${relative(process.cwd(), out) || out}: ${crates.length} crates, ${js.length} JavaScript libraries, ` +
    `${texts.size} distinct licence texts, ${noFile.length} without a licence file`,
);
