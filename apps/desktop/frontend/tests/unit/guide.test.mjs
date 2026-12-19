// The user guide: its Markdown dialect, and that the built guide holds
// together (every page reachable, search finds pages by their words).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parsePage, parseInline } from '../../scripts/guidemd.mjs';
import { GUIDE } from '../../src/guidepages.js';
import { searchGuide } from '../../src/help.js';

test('inline marks, keys and links', () => {
  assert.deepEqual(parseInline('Press `Ctrl+S` to **save**, *now*. See [Files](files.md).'), [
    { t: 'text', v: 'Press ' },
    { t: 'code', v: 'Ctrl+S' },
    { t: 'text', v: ' to ' },
    { t: 'bold', v: 'save' },
    { t: 'text', v: ', ' },
    { t: 'italic', v: 'now' },
    { t: 'text', v: '. See ' },
    { t: 'link', v: 'Files', to: 'files.md' },
    { t: 'text', v: '.' },
  ]);
});

test('blocks: headings, lists, tips, pictures and wrapped list items', () => {
  const page = parsePage(
    [
      '# Title',
      'One line',
      'and the next.',
      '',
      '## Steps',
      '1. First',
      '2. Second',
      '   still second',
      '- A',
      '> A tip',
      '> on two lines',
      '![What it shows](img/shot.jpg)',
      '### Small',
    ].join('\n'),
  );
  assert.equal(page.title, 'Title');
  assert.deepEqual(
    page.blocks.map((b) => b.t),
    ['p', 'h2', 'ol', 'ul', 'tip', 'img', 'h3'],
  );
  assert.deepEqual(page.blocks[0].c, [{ t: 'text', v: 'One line and the next.' }]);
  assert.equal(page.blocks[2].items.length, 2);
  assert.equal(page.blocks[2].items[1].map((i) => i.v).join(''), 'Second still second');
  assert.equal(page.blocks[4].c[0].v, 'A tip on two lines');
  assert.deepEqual(page.blocks[5], { t: 'img', alt: 'What it shows', src: 'img/shot.jpg' });
});

test('text to copy is kept exactly, and must be closed', () => {
  const page = parsePage('# T\nBefore\n```\n{ "a": "C:\\\\x" }\n  two  spaces\n```\nAfter');
  assert.deepEqual(page.blocks.map((b) => b.t), ['p', 'pre', 'p']);
  assert.equal(page.blocks[1].v, '{ "a": "C:\\\\x" }\n  two  spaces');
  assert.throws(() => parsePage('# T\n```\nopen'), /not closed/);
});

test('mistakes are refused, not dropped', () => {
  assert.throws(() => parsePage('No title'), /first line/);
  assert.throws(() => parsePage('# T\n#### Too deep'), /headings/);
  assert.throws(() => parsePage('# T\n![no folder](shot.jpg)'), /picture/);
  assert.throws(() => parsePage('# T\n![bad](https/x.jpg)'), /picture/);
});

test('every page is in the contents and every link goes to a page', () => {
  const listed = GUIDE.chapters.flatMap((c) => c.pages);
  assert.deepEqual([...listed].sort(), Object.keys(GUIDE.pages).sort());
  for (const [id, page] of Object.entries(GUIDE.pages)) {
    for (const b of page.blocks) {
      for (const inl of [b.c || [], ...(b.items || [])]) {
        for (const i of inl) if (i.t === 'link') assert.ok(GUIDE.pages[i.to], `${id} links to ${i.to}`);
      }
    }
  }
  for (const id of Object.values(GUIDE.context)) assert.ok(GUIDE.pages[id]);
});

test('search finds pages by their words, title matches first', () => {
  assert.deepEqual(searchGuide(''), []);
  const hits = searchGuide('passphrase');
  assert.equal(hits[0], 'protect');
  assert.ok(searchGuide('bangla arabic').includes('fonts-languages'));
  assert.deepEqual(searchGuide('zebra-crossing-unicorn'), []);
});
