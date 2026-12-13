// Unit tests for the editor <-> AST bridge. Run with `node --test tests/unit`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { schema } from '../../src/schema.js';
import { docToNode, nodeToBlock, snapshot, diff, blockToNode } from '../../src/ast.js';

// Applies commands with the same index rules as crates/docugrid-ast/src/command.rs.
function apply(model, cmds) {
  const secs = model.map((s) => ({ ...s, blocks: [...s.blocks] }));
  const check = (i, len, what) => {
    if (!Number.isInteger(i) || i < 0 || i > len) throw new Error(`${what}: index ${i} out of 0..=${len}`);
  };
  const locate = (id) => {
    for (const s of secs) {
      const i = s.blocks.indexOf(id);
      if (i !== -1) return [s, i];
    }
    throw new Error(`unknown block ${id}`);
  };
  const sec = (id) => {
    const s = secs.find((x) => x.id === id);
    if (!s) throw new Error(`unknown section ${id}`);
    return s;
  };
  for (const c of cmds) {
    switch (c.op) {
      case 'insert_section':
        check(c.index, secs.length, 'insert_section');
        if (secs.some((s) => s.id === c.section.id)) throw new Error('duplicate section');
        secs.splice(c.index, 0, { id: c.section.id, master_page: c.section.master_page, title: c.section.title ?? null, blocks: c.section.blocks.map((b) => b.id) });
        break;
      case 'remove_section': {
        if (secs.length === 1) throw new Error('last section');
        secs.splice(secs.indexOf(sec(c.section)), 1);
        break;
      }
      case 'move_section': {
        const s = sec(c.section);
        secs.splice(secs.indexOf(s), 1);
        check(c.index, secs.length, 'move_section');
        secs.splice(c.index, 0, s);
        break;
      }
      case 'update_section': {
        const s = sec(c.section);
        s.master_page = c.master_page;
        s.title = c.title ?? null;
        break;
      }
      case 'insert_block': {
        const s = sec(c.section);
        check(c.index, s.blocks.length, 'insert_block');
        secs.forEach((x) => { if (x.blocks.includes(c.block.id)) throw new Error('duplicate block'); });
        s.blocks.splice(c.index, 0, c.block.id);
        break;
      }
      case 'remove_block': {
        const [s, i] = locate(c.block);
        s.blocks.splice(i, 1);
        break;
      }
      case 'replace_block':
        locate(c.block.id);
        break;
      case 'move_block': {
        const [from, bi] = locate(c.block);
        const to = sec(c.section);
        check(c.index, to.blocks.length - (from === to ? 1 : 0), 'move_block');
        from.blocks.splice(bi, 1);
        to.blocks.splice(c.index, 0, c.block);
        break;
      }
      default:
        throw new Error(`unexpected op ${c.op}`);
    }
  }
  return secs;
}

const modelOf = (snap) => snap.map((s) => ({ id: s.id, master_page: s.master_page, title: s.title ?? null, blocks: s.blocks.map((b) => b.id) }));

const para = (id, text) => ({ id, content: { type: 'paragraph', style: 'body', align: 'start', inlines: text ? [{ type: 'text', text }] : [] } });
const astDoc = (sections) => ({
  schema_version: 1,
  title: 'T',
  sections: sections.map(([id, blocks, master = 'portrait']) => ({ id, master_page: master, blocks: blocks.map(([bid, t]) => para(bid, t)) })),
  comments: [],
});
const pm = (sections) => docToNode(astDoc(sections));

// Like the editor: an empty section's filler line is not in Rust until typed in.
const snap = (d) => snapshot(d).map((s) => ({ ...s, blocks: s.blocks.filter((b) => b.id) }));

function roundTrip(before, after) {
  const b = snap(before);
  const a = snap(after);
  const cmds = diff(b, a);
  const result = apply(modelOf(b), cmds);
  assert.deepEqual(result, modelOf(a));
  return cmds;
}

test('paragraph round trip keeps text, style and alignment', () => {
  const block = { id: 'b1', dir: 'rtl', lang: 'ar', content: { type: 'paragraph', style: 'body', align: 'center', inlines: [{ type: 'text', text: 'مرحبا', marks: { bold: true, color: '#1F4E79' } }] } };
  assert.deepEqual(nodeToBlock(blockToNode(block)), block);
});

test('no change gives no commands', () => {
  const d = pm([['s1', [['b1', 'a'], ['b2', 'b']]]]);
  assert.deepEqual(diff(snapshot(d), snapshot(d)), []);
});

test('typing in one block gives one replace_block', () => {
  const cmds = roundTrip(pm([['s1', [['b1', 'a'], ['b2', 'b']]]]), pm([['s1', [['b1', 'ab'], ['b2', 'b']]]]));
  assert.deepEqual(cmds.map((c) => c.op), ['replace_block']);
  assert.equal(cmds[0].block.content.inlines[0].text, 'ab');
});

test('insert, remove and reorder blocks', () => {
  roundTrip(pm([['s1', [['b1', 'a'], ['b2', 'b'], ['b3', 'c']]]]), pm([['s1', [['b3', 'c'], ['b4', 'd'], ['b1', 'a']]]]));
});

test('moving a block down past others in the same section', () => {
  roundTrip(pm([['s1', [['b1'], ['b2'], ['b3'], ['b4']]]]), pm([['s1', [['b2'], ['b3'], ['b4'], ['b1']]]]));
});

test('moving blocks between sections and removing a section', () => {
  roundTrip(
    pm([['s1', [['b1'], ['b2']]], ['s2', [['b3'], ['b4']]]]),
    pm([['s2', [['b2'], ['b3'], ['b1'], ['b4']]]]),
  );
});

test('new sections, reordered sections and master page changes', () => {
  roundTrip(
    pm([['s1', [['b1']]], ['s2', [['b2']]], ['s3', [['b3']]]]),
    pm([['s3', [['b3']], 'landscape'], ['s4', [['b5']]], ['s1', [['b1'], ['b2']]]]),
  );
});

test('random edits always replay exactly under Rust index rules', () => {
  let seed = 7;
  const rand = (n) => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed % n; };
  for (let round = 0; round < 400; round++) {
    const nb = 1 + rand(6);
    const pool = Array.from({ length: nb + 3 }, (_, i) => `b${i}`);
    const make = () => {
      const ids = pool.filter(() => rand(3) > 0);
      if (ids.length === 0) ids.push(pool[0]);
      for (let i = ids.length - 1; i > 0; i--) { const j = rand(i + 1); [ids[i], ids[j]] = [ids[j], ids[i]]; }
      const secIds = ['s0', 's1', 's2', 's3'].filter(() => rand(2) === 0);
      if (secIds.length === 0) secIds.push('s0');
      const secs = secIds.map((s) => [s, [], rand(4) === 0 ? 'landscape' : 'portrait']);
      for (const id of ids) secs[rand(secs.length)][1].push([id, rand(2) ? 'x' : 'y']);
      return pm(secs);
    };
    roundTrip(make(), make());
  }
});

test('list and atom blocks survive a round trip', () => {
  const blocks = [
    { id: 'l1', content: { type: 'list', ordered: true, items: [{ inlines: [{ type: 'text', text: 'one' }] }, { inlines: [{ type: 'text', text: 'two' }], children: [{ inlines: [{ type: 'text', text: 'two.a' }] }] }] } },
    { id: 't1', content: { type: 'table', table: 'Deposits', layout: 'auto' } },
    { id: 'c1', content: { type: 'chart', chart: 'chart1', width: 'full', caption: 'Deposits by branch' } },
    { id: 'e1', content: { type: 'equation', latex: 'x^2' } },
    { id: 'p1', content: { type: 'page_break' } },
  ];
  for (const b of blocks) {
    const node = blockToNode(b);
    assert.ok(node, b.id);
    assert.deepEqual(nodeToBlock(node), b);
  }
  assert.ok(schema.nodes.section);
});
