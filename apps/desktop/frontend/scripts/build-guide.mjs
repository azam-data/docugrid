// Builds the user guide (docs/guide) into the app:
//   src/guidepages.js  the pages as plain data, bundled into ui/app.js
//   ../ui/help/img/    the screenshots, shown by the Help panel
//   docs/guide/README.md  a contents page for reading the guide on GitHub
//
// Checks every link and picture. With --strict (npm run check) a missing
// picture is an error; a plain build only warns, so the screenshots can be
// taken after the pages are written.
import { readFileSync, writeFileSync, readdirSync, mkdirSync, copyFileSync, rmSync, existsSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { parsePage } from './guidemd.mjs';

const here = new URL('..', import.meta.url).pathname;
const guideDir = join(here, '../../../docs/guide');
const imgDir = join(guideDir, 'img');
const outJs = join(here, 'src/guidepages.js');
const outImg = join(here, '../ui/help/img');

const MAX_IMAGE = 250 * 1024;
const MAX_TOTAL = 3 * 1024 * 1024;

export function buildGuide({ strict = false } = {}) {
  const problems = [];
  const warnings = [];
  const contents = JSON.parse(readFileSync(join(guideDir, 'contents.json'), 'utf8'));
  const ids = contents.chapters.flatMap((c) => c.pages);
  const seen = new Set();
  for (const id of ids) {
    if (seen.has(id)) problems.push(`contents.json lists ${id} twice`);
    seen.add(id);
  }
  for (const f of readdirSync(guideDir).filter((f) => f.endsWith('.md') && f !== 'README.md')) {
    if (!seen.has(f.slice(0, -3))) problems.push(`${f} is not in contents.json`);
  }

  const pages = {};
  const used = new Set();
  for (const id of ids) {
    const file = join(guideDir, `${id}.md`);
    if (!existsSync(file)) {
      problems.push(`contents.json lists ${id}, but ${id}.md is missing`);
      continue;
    }
    let page;
    try {
      page = parsePage(readFileSync(file, 'utf8'), `${id}.md`);
    } catch (e) {
      problems.push(e.message);
      continue;
    }
    const walk = (inl) => {
      for (const i of inl) {
        if (i.t !== 'link') continue;
        const m = i.to.match(/^([a-z0-9-]+)\.md$/);
        if (!m || !seen.has(m[1])) problems.push(`${id}.md: the link to ${i.to} goes nowhere`);
        else i.to = m[1];
      }
    };
    for (const b of page.blocks) {
      if (b.c) walk(b.c);
      if (b.items) b.items.forEach(walk);
      if (b.t === 'img') {
        used.add(b.src.slice(4));
        if (!b.alt.trim()) problems.push(`${id}.md: the picture ${b.src} needs words saying what it shows`);
        if (!existsSync(join(guideDir, b.src))) (strict ? problems : warnings).push(`${id}.md: ${b.src} is missing`);
      }
    }
    pages[id] = page;
  }
  for (const [key, id] of Object.entries(contents.context || {})) {
    if (!seen.has(id)) problems.push(`contents.json: help for ${key} points at ${id}, which is not a page`);
  }

  const images = existsSync(imgDir) ? readdirSync(imgDir).filter((f) => /\.(jpg|png)$/.test(f)) : [];
  let total = 0;
  for (const f of images) {
    const size = statSync(join(imgDir, f)).size;
    total += size;
    if (!used.has(f)) problems.push(`img/${f} is not used by any page`);
    if (size > MAX_IMAGE) problems.push(`img/${f} is ${Math.round(size / 1024)} KB (limit ${MAX_IMAGE / 1024} KB)`);
  }
  if (total > MAX_TOTAL) problems.push(`the pictures add up to ${(total / 1048576).toFixed(1)} MB (limit 3 MB)`);

  for (const w of warnings) console.warn(`guide: ${w}`);
  if (problems.length) {
    for (const p of problems) console.error(`guide: ${p}`);
    throw new Error(`the user guide has ${problems.length} problem(s)`);
  }

  const data = { chapters: contents.chapters, context: contents.context || {}, pages };
  writeFileSync(
    outJs,
    `// The user guide, built from docs/guide by scripts/build-guide.mjs. Do not edit.\nexport const GUIDE = ${JSON.stringify(data, null, 1)};\n`,
  );

  rmSync(outImg, { recursive: true, force: true });
  mkdirSync(outImg, { recursive: true });
  for (const f of images) copyFileSync(join(imgDir, f), join(outImg, f));

  const readme = [
    '# DocuGrid user guide',
    '',
    'The same pages open inside the app: press **F1**, or the **?** button at the bottom of the left rail.',
    'This contents page is made from contents.json by apps/desktop/frontend/scripts/build-guide.mjs.',
    '',
  ];
  for (const c of contents.chapters) {
    readme.push(`## ${c.title}`, '');
    for (const id of c.pages) if (pages[id]) readme.push(`- [${pages[id].title}](${id}.md)`);
    readme.push('');
  }
  writeFileSync(join(guideDir, 'README.md'), readme.join('\n'));

  console.log(`guide: ${ids.length} pages, ${images.length} pictures (${Math.round(total / 1024)} KB)`);
  return data;
}

if (import.meta.url === `file://${process.argv[1]}`) {
  try {
    buildGuide({ strict: process.argv.includes('--strict') });
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
