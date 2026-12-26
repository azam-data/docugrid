// Track changes: what an edit becomes while changes are tracked.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { joinBackward, joinForward, setBlockType, splitBlock } from 'prosemirror-commands';
import { Slice, Fragment } from 'prosemirror-model';
import { AllSelection, EditorState, NodeSelection, TextSelection } from 'prosemirror-state';
import { listOf, schema } from '../../src/schema.js';
import { docToNode, nodeToBlock, nodesToInlines } from '../../src/ast.js';
import { isGone, liveText, passGone, tracked, untracked, withoutDeleted } from '../../src/trackmodel.js';

const RANA = { author: 'Rana', at: '2026-12-26T21:30:00+06:00' };
const LATER = { author: 'Rana', at: '2026-12-26T21:35:00+06:00' };
const MINA = { author: 'Mina', at: '2026-12-26T21:31:00+06:00' };

const T = (text, track) => (track ? { type: 'text', text, marks: { track } } : { type: 'text', text });
const PILL = { type: 'data_pill', reference: 'S!A1' };

/** A report of paragraphs, each a text or inlines. */
function report(...paragraphs) {
  const blocks = paragraphs.map((p, i) => ({ id: `p${i}`, content: { type: 'paragraph', inlines: typeof p === 'string' ? [T(p)] : p } }));
  return withBlocks(blocks);
}

const withBlocks = (blocks) => EditorState.create({ doc: docToNode({ sections: [{ id: 's', master_page: 'report-body', blocks }] }) });
const P = (id, text, track) => ({ id, ...(track && { track }), content: { type: 'paragraph', inlines: text ? [T(text)] : [] } });
const TABLE = (track) => ({ id: 't', ...(track && { track }), content: { type: 'table', table: 'Capital' } });
const LIST = (...items) => ({ id: 'l', content: { type: 'list', ordered: false, items } });
const item = (text, children = []) => ({ inlines: text ? [T(text)] : [], children });

/** Each paragraph as text: `[-gone-]`, `[+new+]`, `|` the cursor, `*` what
 * is not text, `¶+` and `¶-` an end put in or taken out; `<table>` another
 * block, with the same signs. */
function shown(state) {
  const out = [];
  const { from, to } = state.selection;
  state.doc.descendants((node, pos) => {
    const { inserted, deleted } = node.attrs.track || {};
    const signs = `${inserted ? '+' : ''}${deleted ? '-' : ''}`;
    if (node.isAtom) out.push(`<${node.attrs.table ?? node.type.name}>${signs}`);
    if (!node.isTextblock) return true;
    let s = '';
    let at = pos + 1;
    const caret = () => {
      if (at === from || at === to) s += '|';
    };
    let last = '';
    for (const inline of nodesToInlines(node)) {
      const track = inline.marks?.track || inline.track || {};
      const sign = `${track.inserted ? '+' : ''}${track.deleted ? '-' : ''}`;
      if (sign !== last) {
        if (last) s += `${last}]`;
        caret();
        if (sign) s += `[${sign}`;
      }
      for (const [i, c] of [...(inline.type === 'text' ? inline.text : '*')].entries()) {
        if (i || sign === last) caret();
        s += c;
        at += c.length;
      }
      last = sign;
    }
    if (last) s += `${last}]`;
    caret();
    out.push(signs ? `${s}¶${signs}` : s);
    return false;
  });
  return out.join(' / ');
}

const at = (state, paragraph, offset) => {
  let pos = 1;
  for (let i = 0; i < paragraph; i += 1) pos += state.doc.firstChild.child(i).nodeSize;
  return pos + 1 + offset;
};
const select = (state, a, b = a) => state.apply(state.tr.setSelection(TextSelection.create(state.doc, a, b)));
const edit = (state, make, who = RANA) => state.apply(tracked(make(state.tr, state), state, who));
const type = (state, text, who) => edit(state, (tr) => tr.insertText(text), who);
const back = (state, who) => edit(state, (tr, { selection: { from, to } }) => tr.delete(from === to ? from - 1 : from, to), who);
const command = (state, run, who = RANA) => {
  let next = state;
  run(state, (tr) => {
    next = state.apply(tracked(tr, state, who));
  });
  return next;
};

test('typed letters are put in, as one change', () => {
  let s = select(report('Net income'), 6);
  s = type(type(type(s, 'x'), 'y', LATER), 'z', LATER);
  assert.equal(shown(s), 'Net [+xyz+]|income');
  const [, put] = nodesToInlines(s.doc.firstChild.firstChild);
  assert.deepEqual(put, T('xyz', { inserted: RANA }));
  // Long after, it is another change.
  s = type(s, 'w', { author: 'Rana', at: '2026-12-26T22:30:00+06:00' });
  assert.equal(nodesToInlines(s.doc.firstChild.firstChild).length, 4);
});

test('Backspace and Delete strike letters out and move on', () => {
  let s = select(report('Net income'), 5);
  s = back(back(s));
  assert.equal(shown(s), 'N|[-et-] income');
  const forward = (state) => edit(state, (tr, { selection: { head } }) => tr.delete(head, head + 1));
  s = forward(forward(forward(s)));
  assert.equal(shown(s), 'N[-et -]|income');
  // Over what is deleted already, only the cursor moves.
  const before = s.doc;
  s = back(s);
  assert.ok(s.doc.eq(before));
  assert.equal(shown(s), 'N[-et| -]income');
});

test('one’s own new words just go; another’s stay, struck out', () => {
  let s = type(select(report('ab'), 3), 'new');
  s = back(s);
  assert.equal(shown(s), 'a[+ne+]|b');
  s = back(s, MINA);
  assert.equal(shown(s), 'a[+n+]|[+-e+-]b');
  const [, , e] = nodesToInlines(s.doc.firstChild.firstChild);
  assert.deepEqual(e, T('e', { inserted: RANA, deleted: MINA }));
});

test('typing over a selection strikes it out and puts the new after it', () => {
  let s = select(report([T('Net '), PILL, T(' rose')]), 4, 10);
  s = type(s, 'a');
  s = type(s, 'b');
  assert.equal(shown(s), 'Ne[-t * ro-][+ab+]|se');
  const inlines = nodesToInlines(s.doc.firstChild.firstChild);
  assert.deepEqual(inlines[2], { ...PILL, track: { deleted: RANA } });
  // Read back from the file it is the same.
  const again = docToNode({ sections: [{ id: 's', master_page: 'report-body', blocks: [{ id: 'p0', content: { type: 'paragraph', inlines } }] }] });
  assert.ok(again.eq(s.doc));
  assert.equal(liveText(s.doc), 'Neabse');
});

test('a selection over paragraphs is struck out in each', () => {
  let s = report('First one', 'Second', 'Third one');
  s = select(s, at(s, 0, 6), at(s, 2, 5));
  assert.equal(shown(back(s)), 'First |[-one-]¶- / [-Second-]¶- / [-Third-] one');
  assert.equal(shown(type(s, 'x')), 'First [-one-]¶- / [-Second-]¶- / [-Third-][+x+]| one');
});

test('Enter puts an end in; Backspace takes one’s own out again', () => {
  const start = select(report('One two', 'three'), 4);
  let s = command(select(start, 5), splitBlock);
  assert.equal(shown(s), 'One¶+ / | two / three');
  // By another it is struck out, and the cursor goes past it.
  assert.equal(shown(command(s, joinBackward, MINA)), 'One|¶+- /  two / three');
  s = command(s, joinBackward);
  assert.equal(shown(s), 'One| two / three');
  assert.ok(s.doc.eq(start.doc));
  // An empty line of one's own goes whole.
  s = command(select(s, at(s, 0, 7)), splitBlock);
  s = edit(s, (tr, { selection: { $from } }) => tr.delete($from.before(), $from.after()));
  assert.ok(s.doc.eq(start.doc));
});

test('joining older paragraphs strikes the end out and moves on', () => {
  const s = report('One', 'two', 'three');
  let next = command(select(s, at(s, 1, 0)), joinBackward);
  assert.equal(shown(next), 'One|¶- / two / three');
  next = command(select(s, at(s, 0, 3)), joinForward);
  assert.equal(shown(next), 'One¶- / |two / three');
  // Again it only moves.
  assert.ok(command(select(next, at(next, 1, 0)), joinBackward).doc.eq(next.doc));
});

test('a new end in a paragraph whose own is a change already', () => {
  const s = withBlocks([P('a', 'One two', { deleted: MINA }), P('b', 'x')]);
  const next = command(select(s, 5), splitBlock);
  assert.equal(shown(next), 'One¶+ / | two¶- / x');
  assert.ok(command(next, joinBackward).doc.eq(s.doc));
  // Not tracked, each end keeps its own as well.
  const plain = (state, run) => {
    let out = state;
    run(state, (tr) => {
      out = state.apply(untracked(tr, state));
    });
    return out;
  };
  const split = plain(select(s, 5), splitBlock);
  assert.equal(shown(split), 'One / | two¶- / x');
  assert.ok(plain(split, joinBackward).doc.eq(s.doc));
});

test('a table is taken out whole, one’s own just goes', () => {
  const node = (state) => edit(state, (tr) => tr.delete(6, 7));
  let s = withBlocks([P('a', 'One'), TABLE(), P('b', 'two')]);
  s = node(s);
  assert.equal(shown(s).replace('|', ''), 'One / <Capital>- / two');
  assert.deepEqual(nodeToBlock(s.doc.firstChild.child(1)).track, { deleted: RANA });
  assert.equal(shown(node(withBlocks([P('a', 'One'), TABLE({ inserted: RANA }), P('b', 'two')]))).replace('|', ''), 'One / two');
  // Selected with the text around it.
  s = withBlocks([P('a', 'One'), TABLE(), P('b', 'two')]);
  s = back(select(s, 3, 9));
  assert.equal(shown(s), 'O|[-ne-]¶- / <Capital>- / [-t-]wo');
  assert.equal(withoutDeleted(s.doc.slice(2, s.doc.content.size - 2)).content.childCount, 2);
  assert.ok(isGone(s.doc.firstChild.child(1)));
  // Beside one that is out already, the cursor goes past it.
  s = withBlocks([P('a', 'One'), TABLE({ deleted: MINA }), P('b', 'two')]);
  assert.equal(shown(command(select(s, 8), passGone(-1))), 'One| / <Capital>- / two');
  assert.equal(shown(command(select(s, 5), passGone(1))), 'One / <Capital>- / |two');
  assert.equal(passGone(-1)(select(s, 9)), false);
  assert.equal(passGone(-1)(select(withBlocks([P('a', 'One'), TABLE(), P('b', 'two')]), 8)), false);
});

test('blocks put in, and in place of an empty line of one’s own', () => {
  const table = docToNode({ sections: [{ id: 's', master_page: 'm', blocks: [TABLE()] }] }).firstChild.firstChild;
  let s = report('One', 'two');
  s = command(select(s, at(s, 0, 3)), splitBlock);
  s = edit(s, (tr, { selection: { $from } }) => tr.replaceWith($from.before(), $from.after(), table));
  assert.equal(shown(s).replace('|', ''), 'One / <Capital>+ / two');
  s = edit(report('One', 'two'), (tr) => tr.insert(6, table).insert(7, schema.nodes.paragraph.create()));
  assert.equal(shown(s).replace('|', ''), 'One / <Capital>+ / ¶+ / two');
});

test('whole paragraphs and the only one of a section', () => {
  let s = report('One', 'two');
  s = edit(s, (tr) => tr.delete(1, 6));
  assert.equal(shown(s).replace('|', ''), '[-One-]¶- / two');
  s = edit(report('One'), (tr) => tr.replaceWith(1, 6, schema.nodes.paragraph.create()));
  assert.equal(shown(s).replace('|', ''), '[-One-]¶-');
  s = edit(withBlocks([P('a', '', { inserted: RANA })]), (tr) => tr.replaceWith(1, 3, schema.nodes.paragraph.create()));
  assert.equal(shown(s), '|');
});

test('everything selected and deleted, over sections', () => {
  const section = (id, ...blocks) => ({ id, master_page: 'm', blocks });
  const doc = docToNode({ sections: [section('s', P('a', 'One'), TABLE()), section('z', P('b', 'two'))] });
  const s = edit(EditorState.create({ doc }), (tr, state) => tr.setSelection(new AllSelection(state.doc)).deleteSelection());
  assert.equal(shown(s).replace('|', ''), '[-One-]¶- / <Capital>- / [-two-]¶-');
  assert.equal(s.doc.childCount, 2);
});

test('list items: Enter, leaving the list, and taken out', () => {
  const list = withBlocks([LIST(item('one'), item('two', [item('in')])), P('p', 'x')]);
  const enter = (state) => edit(state, (tr, { selection: { head } }) => tr.split(head, 2));
  let s = enter(select(list, 7));
  assert.equal(shown(s), 'one¶+ / | / two / in / x');
  const leave = (tr, { selection: { $from } }) => {
    tr.insert($from.after(2), schema.nodes.paragraph.create());
    return tr.delete($from.before(4 - 1), $from.after(4 - 1));
  };
  s = edit(s, leave);
  assert.equal(shown(s).replace('|', ''), 'one / two / in / ¶+ / x');
  s = back(select(list, 5, 13));
  assert.equal(shown(s), 'o|[-ne-]¶- / [-tw-]o / in / x');
  const block = nodeToBlock(s.doc.firstChild.firstChild);
  assert.deepEqual(block.content.items[0].track, { deleted: RANA });
  assert.equal(block.track, undefined);
  assert.ok(docToNode({ sections: [{ id: 's', master_page: 'report-body', blocks: [block, P('p', 'x')] }] }).eq(s.doc));
  // Made a list, a paragraph's end is its item's.
  const p = withBlocks([P('a', 'One', { inserted: MINA })]).doc.firstChild.firstChild;
  assert.deepEqual(nodeToBlock(listOf(p, true)).content.items, [{ inlines: [T('One')], track: { inserted: MINA } }]);
});

test('a paste of paragraphs is put in', () => {
  let s = select(report('One two'), 5);
  const p = (text) => schema.nodes.paragraph.create(null, schema.text(text));
  const slice = new Slice(Fragment.from([p('a'), p('b')]), 1, 1);
  s = edit(s, (tr) => tr.replaceSelection(slice));
  assert.equal(shown(s), 'One[+a+]¶+ / [+b+]| two');
});

test('blocks moved keep their words; a copy of a block is put in', () => {
  const s = report('One', [T('T'), T('w', { inserted: MINA }), T('o', { deleted: MINA })]);
  const size = s.doc.firstChild.child(0).nodeSize;
  const first = s.doc.firstChild.child(0);
  const second = s.doc.firstChild.child(1);
  const moved = edit(s, (tr) => tr.delete(1, 1 + size).insert(1 + second.nodeSize, first));
  assert.equal(shown(moved).replaceAll('|', ''), 'T[+w+][-o-] / One');
  const copy = edit(s, (tr) => tr.insert(1 + size, second));
  assert.equal(shown(copy).replaceAll('|', ''), 'One / [+Tw+][-o-]¶+ / T[+w+][-o-]');
});

test('several steps: a correction, and words moved', () => {
  // The word before the cursor is one's own, but for its first letter.
  let s = type(select(report('t'), 3), 'eh ');
  s = edit(s, (tr) => tr.insertText('the', 2, 5));
  assert.equal(shown(s), '[-t-][+the +]|');
  s = report('One two three');
  s = edit(s, (tr) => {
    tr.delete(6, 10);
    const pos = tr.mapping.map(15);
    tr.insertText(' two', pos);
    return tr.setSelection(TextSelection.create(tr.doc, pos, pos + 4));
  });
  assert.equal(shown(s), 'One [-two -]three|[+ two+]|');
});

test('formatting and a changed live value', () => {
  let s = select(report([T('Net '), PILL]), 2, 5);
  s = edit(s, (tr) => tr.addMark(2, 5, schema.marks.bold.create()));
  assert.equal(shown(s), '|Net| *');
  assert.deepEqual(nodesToInlines(s.doc.firstChild.firstChild)[0].marks, { bold: true, formatted: { ...RANA, was: {} } });
  s = edit(s, (tr) => tr.setNodeMarkup(6, null, { reference: 'S!B2' }).setSelection(NodeSelection.create(tr.doc, 6)));
  const inlines = nodesToInlines(s.doc.firstChild.firstChild);
  assert.deepEqual(inlines.slice(-2), [{ ...PILL, track: { deleted: RANA } }, { type: 'data_pill', reference: 'S!B2', track: { inserted: RANA } }]);
  assert.equal(s.selection.node.attrs.reference, 'S!B2');
});

test('what an edit carries goes along', () => {
  const s = select(report('ab'), 3);
  const tr = tracked(s.tr.insertText('x').setMeta('label', 'Fix').scrollIntoView(), s, RANA);
  assert.equal(tr.getMeta('label'), 'Fix');
  assert.ok(tr.scrolledIntoView);
});

test('not tracked: letters typed in a change are not part of it', () => {
  const s = select(report([T('a'), T('old', { deleted: MINA }), T('b')]), 5);
  const tr = s.tr.insertText('x');
  assert.equal(shown(s.apply(untracked(tr, s))), 'a[-ol-]x|[-d-]b');
  const plain = select(s, 2);
  const same = plain.tr.insertText('y');
  assert.equal(untracked(same, plain), same);
});

test('what is deleted is not copied', () => {
  const s = report([T('a'), T('old', { deleted: MINA }), T('b', { inserted: MINA })]);
  assert.equal(withoutDeleted(s.doc.slice(2, 7)).content.textBetween(0, 2), 'ab');
});

test('how words looked stays with them until they look so again', () => {
  const { bold, italic, comment } = schema.marks;
  const start = report([T('abc'), T('new', { inserted: RANA }), T('old', { deleted: MINA })]);
  const look = (state) => nodesToInlines(state.doc.firstChild.firstChild).map((i) => [i.text, i.marks?.formatted?.was, i.marks?.formatted?.author]);
  let s = edit(start, (tr) => tr.addMark(3, 9, bold.create()));
  assert.deepEqual(look(s), [['a', undefined, undefined], ['bc', {}, 'Rana'], ['new', undefined, undefined], ['o', {}, 'Rana'], ['ld', undefined, undefined]]);
  s = edit(s, (tr) => tr.addMark(4, 5, italic.create()), MINA);
  assert.deepEqual(look(s).slice(1, 3), [['b', {}, 'Rana'], ['c', {}, 'Mina']]);
  // Typed in the middle, letters look the same but were never changed.
  assert.equal(look(type(select(s, 9), 'x')).find(([t]) => t === 'x')[1], undefined);
  s = edit(s, (tr) => tr.removeMark(3, 9, bold).removeMark(4, 5, italic));
  assert.deepEqual(look(s).filter(([, was]) => was), []);
  // Changed and changed back in one edit, and what is no look.
  s = edit(start, (tr) => tr.addMark(3, 4, bold.create()).removeMark(3, 4, bold).addMark(3, 4, comment.create({ id: 'c' })));
  assert.deepEqual(look(s).filter(([, was]) => was), []);
});

test('how a paragraph looked, and a heading made of it', () => {
  const start = select(withBlocks([{ ...P('a', 'One', { deleted: MINA }), format: { space_after_pt: 6 } }, P('b', 'two')]), 3);
  const was = { format: { space_after_pt: 6 }, as: { type: 'paragraph', style: 'normal', align: 'start' } };
  let s = command(start, setBlockType(schema.nodes.heading, { level: 2 }));
  const track = () => nodeToBlock(s.doc.firstChild.firstChild).track;
  assert.deepEqual(track(), { deleted: MINA, formatted: { ...RANA, was } });
  s = edit(s, (tr) => tr.setNodeMarkup(1, null, { ...tr.doc.nodeAt(1).attrs, level: 1 }), MINA);
  assert.deepEqual(track().formatted, { ...MINA, was });
  s = edit(s, (tr) => tr.setNodeMarkup(1, schema.nodes.paragraph, { id: 'a', format: { space_after_pt: 6 } }));
  assert.deepEqual(track(), { deleted: MINA });
  s = edit(start, (tr) => tr.setNodeAttribute(1, 'format', null));
  assert.deepEqual(track().formatted.was, was);
  // A paragraph all of one's own is new as it is.
  s = withBlocks([{ id: 'a', track: { inserted: RANA }, content: { type: 'paragraph', inlines: [T('n', { inserted: RANA })] } }]);
  s = edit(s, (tr) => tr.setNodeMarkup(1, null, { ...tr.doc.nodeAt(1).attrs, align: 'end' }));
  assert.deepEqual(track(), { inserted: RANA });
});
