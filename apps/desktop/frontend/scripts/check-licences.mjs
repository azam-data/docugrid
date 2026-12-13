// Every package that ends up in the bundle (and the build tools) must carry
// a permissive licence.
import { readFileSync } from 'node:fs';

const allowed = new Set(['MIT', 'Apache-2.0', 'ISC', 'BSD-2-Clause', 'BSD-3-Clause', '0BSD']);
const lock = JSON.parse(readFileSync(new URL('../package-lock.json', import.meta.url), 'utf8'));
let problems = 0;
let count = 0;
for (const [path, info] of Object.entries(lock.packages || {})) {
  if (!path) continue;
  count += 1;
  const licence = info.license;
  if (!licence || !allowed.has(licence)) {
    console.error(`${path}: licence ${licence || 'unknown'} is not on the allowed list`);
    problems += 1;
  }
}
if (problems) process.exit(1);
console.log(`check-licences: ${count} packages, all permissive`);
