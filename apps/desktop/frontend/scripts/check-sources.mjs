// Our own UI sources may not load or run anything from outside the app,
// and may not turn strings into HTML or code.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const here = new URL('..', import.meta.url).pathname;
const files = readdirSync(join(here, 'src'))
  .filter((f) => f.endsWith('.js'))
  .map((f) => join(here, 'src', f));

const banned = [
  [/https?:\/\/[A-Za-z0-9]/, 'a web address'],
  [/\bfetch\s*\(/, 'fetch()'],
  [/XMLHttpRequest|WebSocket|EventSource|sendBeacon/, 'a network API'],
  [/\.innerHTML\b|\.outerHTML\b|insertAdjacentHTML|document\.write/, 'HTML from a string'],
  [/\beval\s*\(|new\s+Function\s*\(/, 'code from a string'],
  [/setTimeout\s*\(\s*['"`]|setInterval\s*\(\s*['"`]/, 'a timer from a string'],
  [/import\s*\(/, 'a dynamic import'],
  [/localStorage|sessionStorage|indexedDB/, 'browser storage (report data stays in Rust)'],
  [/window\.open\s*\(|location\.(href|assign|replace)/, 'navigation'],
];

let problems = 0;
for (const file of files) {
  const lines = readFileSync(file, 'utf8').split('\n');
  lines.forEach((line, i) => {
    // The SVG namespace URI is an identifier, not a request.
    const text = line.replace("'http://www.w3.org/2000/svg'", "'svg-ns'");
    for (const [re, what] of banned) {
      if (re.test(text)) {
        console.error(`${file}:${i + 1}: ${what} is not allowed in the UI sources`);
        problems += 1;
      }
    }
  });
}
if (problems) process.exit(1);
console.log(`check-sources: ${files.length} files clean`);
