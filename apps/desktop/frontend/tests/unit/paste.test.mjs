// The parts of a paste that need no page (Phase 11): styles as Word and
// Excel write them, and the pictures in a copy's RTF.
import test from 'node:test';
import assert from 'node:assert/strict';
import { applyStyle, cssColor, halfPoints, readSheet } from '../../src/pastestyle.js';
import { rtfPictures } from '../../src/pastertf.js';

test('colours come out as #rrggbb or not at all', () => {
  assert.equal(cssColor('red'), '#ff0000');
  assert.equal(cssColor('#2F5496'), '#2f5496');
  assert.equal(cssColor('#abc'), '#aabbcc');
  assert.equal(cssColor('rgb(1, 2, 255)'), '#0102ff');
  assert.equal(cssColor('rgba(0, 0, 0, 0)'), null);
  for (const v of ['windowtext', 'transparent', 'inherit', 'url(https://evil.example/)', 'red;x', '']) assert.equal(cssColor(v), null, v);
});

test('sizes come out in half points', () => {
  assert.equal(halfPoints('11.0pt'), 22);
  assert.equal(halfPoints('16px'), 24);
  for (const v of ['1.2em', '0pt', '9999pt', 'large', '12']) assert.equal(halfPoints(v), null, v);
});

test('a style sheet gives the rules of tags and classes only', () => {
  const sheet = readSheet(`<!-- /* Fonts */ @font-face {font-family:Calibri;}
    @page WordSection1 {size:8.5in 11in;} @media print { p {color:red} }
    p.MsoNormal, li.MsoNormal {font-size:11.0pt; font-family:"Calibri",sans-serif;}
    .xl65 {font-weight:700; background:#FFF2CC;} td {color:black}
    a:hover {color:red} div > p {color:red} #x {color:red} -->`);
  assert.deepEqual([...sheet.keys()].sort(), ['.xl65', 'li.MsoNormal', 'p.MsoNormal', 'td']);
  assert.deepEqual(applyStyle({}, sheet.get('p.MsoNormal')), { size: 22, font: 'Calibri' });
  assert.deepEqual(applyStyle({}, sheet.get('.xl65')), { bold: true, highlight: '#fff2cc' });
});

test('styles set a look, and take an inherited one back', () => {
  const look = applyStyle({ bold: true, color: '#ff0000' }, 'font-weight: normal; color: windowtext; text-decoration: underline line-through; text-align: CENTER');
  assert.deepEqual(look, { bold: false, color: null, underline: true, strike: true, align: 'center' });
  assert.equal(applyStyle({}, 'display:none').hidden, true);
  assert.equal(applyStyle({}, 'mso-list:l0 level2 lfo1').list, 'l0 level2 lfo1');
  assert.equal(applyStyle({}, 'font-family: "x\\"; } body { y"').font, null);
});

test('pictures in RTF come out in order, once each', () => {
  const png = '89504e470d0a1a0a0001020304';
  const jpg = 'ffd8ffe000104a464946000101';
  const rtf = `{\\rtf1\\ansi{\\*\\listtable{\\*\\listpicture{\\pict\\pngblip ${png}}}}{\\header{\\pict\\pngblip ${png}}}
    text \\{ {\\*\\shppict{\\pict{\\*\\picprop{\\sp{\\sn a}{\\sv 1}}}\\picw10\\pngblip\\bliptag-12{\\*\\blipuid 00ff}${png.slice(0, 10)}\r\n${png.slice(10)}}}
    {\\nonshppict{\\pict\\wmetafile8 0102}}{\\*\\shppict{\\pict\\jpegblip ${jpg}}}{\\*\\shppict{\\pict\\emfblip 0102030405060708}}}`;
  const found = rtfPictures(rtf);
  assert.deepEqual(
    found.map((p) => p && [p.mime, Buffer.from(p.base64, 'base64').toString('hex')]),
    [['image/png', png], ['image/jpeg', jpg], null],
  );
  assert.deepEqual(rtfPictures('not rtf {\\pict\\pngblip 00}'), []);
  assert.deepEqual(rtfPictures(`{\\rtf1{\\pict\\pngblip ${'zz'.repeat(20)}`), [null]);
});
