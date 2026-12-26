// Track changes: what an edit becomes while changes are tracked.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { joinBackward, splitBlock } from 'prosemirror-commands';
import { Slice, Fragment } from 'prosemirror-model';
import { EditorState, NodeSelection, TextSelection } from 'prosemirror-state';
import { schema } from '../../src/schema.js';
import { docToNode, nodesToInlines } from '../../src/ast.js';
import { liveText, tracked, untracked, withoutDeleted } from '../../src/trackmodel.js';

const RANA = { author: 'Rana', at: '2026-12-26T21:30:00+06:00' };
const LATER = { author: 'Rana', at: '2026-12-26T21:35:00+06:00' };
const MINA = { author: 'Mina', at: '2026-12-26T21:31:00+06:00' };

const T = (text, track) => (track ? { type: 'text', text, marks: { track } } : { type: 'text', text });
const PILL = { type: 'data_pill', reference: 'S!A1' };

/** A report of paragraphs, each a text or inlines. */
function report(...paragraphs) {
  const blocks = paragraphs.map((p, i) => ({ id: `p${i}`, content: { type: 'paragraph', inlines: typeof p === 'string' ? [T(p)] : p } }));
  return EditorState.create({ doc: docToNode({ sections: [{ id: 's', master_page: 'report-body', blocks }] }) });
}

/** Each paragraph as text: `[-gone-]`, `[+new+]`, `|` the cursor, `*` what
 * is not text. */
function shown(state) {
  const out = [];
  const { from, to } = state.selection;
  state.doc.descendants((node, pos) => {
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
    out.push(s);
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
  assert.equal(shown(back(s)), 'First |[-one-] / [-Second-] / [-Third-] one');
  assert.equal(shown(type(s, 'x')), 'First [-one-] / [-Second-] / [-Third-][+x+]| one');
});

test('paragraphs are split and joined as before', () => {
  let s = report('One two', 'three');
  s = command(select(s, at(s, 0, 3)), splitBlock);
  assert.equal(shown(s), 'One / | two / three');
  s = command(select(s, at(s, 2, 0)), joinBackward);
  assert.equal(shown(s), 'One /  two|three');
});

test('a paste of paragraphs is put in', () => {
  let s = select(report('One two'), 5);
  const p = (text) => schema.nodes.paragraph.create(null, schema.text(text));
  const slice = new Slice(Fragment.from([p('a'), p('b')]), 1, 1);
  s = edit(s, (tr) => tr.replaceSelection(slice));
  assert.equal(shown(s), 'One[+a+] / [+b+]| two');
});

test('blocks moved keep their words; a copy of a block is put in', () => {
  const s = report('One', [T('T'), T('w', { inserted: MINA }), T('o', { deleted: MINA })]);
  const size = s.doc.firstChild.child(0).nodeSize;
  const first = s.doc.firstChild.child(0);
  const second = s.doc.firstChild.child(1);
  const moved = edit(s, (tr) => tr.delete(1, 1 + size).insert(1 + second.nodeSize, first));
  assert.equal(shown(moved).replaceAll('|', ''), 'T[+w+][-o-] / One');
  const copy = edit(s, (tr) => tr.insert(1 + size, second));
  assert.equal(shown(copy).replaceAll('|', ''), 'One / [+Tw+][-o-] / T[+w+][-o-]');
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
