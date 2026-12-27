import test from 'node:test';
import assert from 'node:assert/strict';
import { formFromLook, formFromReady, lookFromForm, READY_LOOKS, sixSizes } from '../../src/reportlookmodel.js';

const type = { body_size_pt: 10.5, heading_size_pt: [17, 13.5, 11.5, 11, 10.5, 10], text_color: '#1F2328', heading_color: '#0B3D6B', link_color: '#0B5CAD', callout_fill: '#EEF3F8', number_headings: true, font: '', hyphenate: false };

test('Headings 4 to 6 follow Heading 3 until they have sizes of their own', () => {
  assert.deepEqual(sixSizes([14, 12, 10.2]), [14, 12, 10.2, 10.2, 10.2, 10]);
  const form = formFromLook(type);
  assert.equal(form.small, false);
  assert.deepEqual(lookFromForm(form).look, { ...type, heading_size_pt: [17, 13.5, 11.5] });
  const own = formFromLook({ ...type, heading_size_pt: [17, 13.5, 11.5, 11, 11, 9] });
  assert.equal(own.small, true);
  assert.deepEqual(lookFromForm(own).look.heading_size_pt, [17, 13.5, 11.5, 11, 11, 9]);
});

test('a size out of range is refused in words', () => {
  const form = formFromLook(type);
  assert.match(lookFromForm({ ...form, body: NaN }).error, /6 to 24/);
  assert.match(lookFromForm({ ...form, h2: 60 }).error, /6 to 48/);
  assert.ok(lookFromForm({ ...form, h5: NaN }).look, 'not shown, not asked for');
});

test('every ready-made look can be applied, the first being DocuGrid’s own', () => {
  const { small, ...own } = formFromReady(READY_LOOKS[0]);
  assert.deepEqual({ ...own, small, numbers: true, font: '', hyphenate: false }, formFromLook(type));
  for (const ready of READY_LOOKS) {
    const { look } = lookFromForm({ ...formFromReady(ready), numbers: false });
    assert.equal(look.number_headings, false);
    for (const color of [look.text_color, look.heading_color, look.link_color, look.callout_fill]) assert.match(color, /^#[0-9A-F]{6}$/);
  }
});
