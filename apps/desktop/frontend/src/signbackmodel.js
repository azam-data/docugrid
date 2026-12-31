// What the Smart Sign-Back Studio says about a scan and a PDF, without the
// page: how a scan was lined up, what has to be ticked before saving, and
// what to offer for a scan that was refused.

/** A scan lined up by what is printed on the page: a weaker check. */
export const isWeaker = (scan) => scan.lined_up_by === 'content';

/** How a scan was lined up, for the list. */
export function linedUpText(scan) {
  return isWeaker(scan) ? 'lined up by its print' : `${scan.marks_found} of 4 marks`;
}

/** Which ticks saving needs. Rust asks for the same ones. */
export function ticksNeeded(scans, pdf) {
  return {
    findings: scans.some((s) => s.tamper),
    weaker: scans.some(isWeaker),
    signature: Boolean(pdf && pdf.digital_signatures),
  };
}

/** Whether every tick that is needed is there. */
export function allTicked(needed, ticked) {
  return Object.keys(needed).every((k) => !needed[k] || ticked[k]);
}

/**
 * What to offer for a scan that was refused: a button each, with what
 * `signback_add_scan` is asked for. The scan needs no picking again.
 */
export function offers(refusal, page) {
  const out = (refusal.alike_pages || []).map((n) => ({ text: `Page ${n}`, args: { page: n, again: true } }));
  if (refusal.line_up === 'content') {
    const args = { line_up: 'content', again: true };
    out.push({ text: 'Line up by its print', args: page ? { ...args, page } : args });
  }
  return out;
}
