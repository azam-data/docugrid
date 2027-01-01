// What the Smart Sign-Back Studio says about a scan and a PDF, without the
// page: how a scan was lined up, what has to be ticked before saving, and
// what to offer for a scan that was refused.

/** A scan lined up by what is printed on the page: a weaker check. */
export const isWeaker = (scan) => scan.lined_up_by === 'content';

/** How a scan was lined up, for the list. */
export function linedUpText(scan) {
  if (scan.spots_by_hand) return `lined up by ${scan.spots_by_hand} spots and its print`;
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
 * `signback_add_scan` is asked for, or `hand` to pick spots first. The scan
 * needs no picking again.
 */
export function offers(refusal, page) {
  const out = (refusal.alike_pages || []).map((n) => ({ text: `Page ${n}`, args: { page: n, again: true } }));
  if (refusal.line_up === 'content') {
    const args = { line_up: 'content', again: true };
    out.push({ text: 'Line up by its print', args: page ? { ...args, page } : args });
  }
  if (refusal.by_hand) out.push({ text: 'Line it up by hand', hand: true });
  return out;
}

// ----- lining up by hand ---------------------------------------------------

/** Most spots, and least. */
export const MOST_SPOTS = 4;
export const LEAST_SPOTS = 3;

/**
 * The spots after a click at (`x`, `y`) on the `page` picture (mm) or the
 * `scan` (pixels). A click on the page starts the next spot, or moves the one
 * still waiting for its place on the scan; a click on the scan gives the
 * waiting spot its place, or moves the last one's. Nothing past four.
 */
export function clickSpot(spots, side, x, y) {
  const out = spots.map((s) => ({ ...s }));
  const last = out[out.length - 1];
  if (side === 'page') {
    if (last && last.scan_x === undefined) {
      last.page_x_mm = x;
      last.page_y_mm = y;
    } else if (out.length < MOST_SPOTS) {
      out.push({ page_x_mm: x, page_y_mm: y });
    }
  } else if (last) {
    last.scan_x = x;
    last.scan_y = y;
  }
  return out;
}

/** What to do next, in words. */
export function spotStep(spots) {
  const done = spots.filter((s) => s.scan_x !== undefined).length;
  const last = spots[spots.length - 1];
  if (last && last.scan_x === undefined) return `Now click the same place on the scan (spot ${spots.length}).`;
  if (done >= MOST_SPOTS) return 'Four spots are matched. Line it up, or clear them to start again.';
  const more = done < LEAST_SPOTS ? ` ${LEAST_SPOTS - done} more needed.` : ' A fourth one helps with a photo.';
  return `Click a sharp corner of the print on the page, such as the start of a line or a table corner, then the same place on the scan.${more}`;
}

/** The spots for `signback_add_scan`, or null while fewer than three are matched. */
export function readySpots(spots) {
  const done = spots.filter((s) => s.scan_x !== undefined);
  if (done.length < LEAST_SPOTS || done.length !== spots.length) return null;
  const r = (v, k) => Math.round(v * k) / k;
  return done.map((s) => ({
    page_x_mm: r(s.page_x_mm, 10),
    page_y_mm: r(s.page_y_mm, 10),
    scan_x: r(s.scan_x, 1),
    scan_y: r(s.scan_y, 1),
  }));
}

/** A click on a picture, as a share of its width and height, in the picture's units. */
export const atShare = (fx, fy, width, height) => [Math.min(1, Math.max(0, fx)) * width, Math.min(1, Math.max(0, fy)) * height];
