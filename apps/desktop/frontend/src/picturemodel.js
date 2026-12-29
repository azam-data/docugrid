// The sums of the Picture tab's tools (Phase 14): cropping, turning and the
// border. No window here. A picture's look is `{ crop, rotate, border, width }`
// as in document.json: the crop in thousandths cut from each edge (null for
// none), degrees clockwise once cropped, `{ color, width }` in tenths of a mm.

/** The least of a picture's width or height that is left, in thousandths. */
export const LEAST = 50;
export const SIDES = ['left', 'top', 'right', 'bottom'];
export const NO_CROP = { left: 0, top: 0, right: 0, bottom: 0 };

const OPPOSITE = { left: 'right', right: 'left', top: 'bottom', bottom: 'top' };
const between = (low, n, high) => Math.min(high, Math.max(low, n));

/** The crop as it is stored: null when nothing is cut away. */
export const storedCrop = (crop) => (crop && SIDES.some((s) => crop[s]) ? crop : null);

/** The part of the width and height that `crop` leaves, 0 to 1. */
export function kept(crop) {
  const c = crop || NO_CROP;
  return { w: 1 - (c.left + c.right) / 1000, h: 1 - (c.top + c.bottom) / 1000 };
}

/** `crop` with `value` cut from `side`; the other sides stay. */
export function cropSide(crop, side, value) {
  const c = crop || NO_CROP;
  return { ...c, [side]: between(0, Math.round(value), 1000 - LEAST - c[OPPOSITE[side]]) };
}

/** `crop` after its `handle` ('n', 'se' .., or 'move' for all of it) went
 * `dx`, `dy` thousandths of the picture. */
export function dragCrop(crop, handle, dx, dy) {
  const c = crop || NO_CROP;
  if (handle === 'move') {
    const x = Math.round(between(-c.left, dx, c.right));
    const y = Math.round(between(-c.top, dy, c.bottom));
    return { left: c.left + x, right: c.right - x, top: c.top + y, bottom: c.bottom - y };
  }
  let next = c;
  if (handle.includes('w')) next = cropSide(next, 'left', c.left + dx);
  if (handle.includes('e')) next = cropSide(next, 'right', c.right - dx);
  if (handle.includes('n')) next = cropSide(next, 'top', c.top + dy);
  if (handle.includes('s')) next = cropSide(next, 'bottom', c.bottom - dy);
  return next;
}

/** `degrees` as 0 to 359. */
export const wholeTurn = (degrees) => ((Math.round(degrees) % 360) + 360) % 360;

/** The way `x`, `y` on a picture turned by `degrees` goes on the page. */
export function turnedBy({ x, y }, degrees) {
  const a = (degrees * Math.PI) / 180;
  return { x: x * Math.cos(a) - y * Math.sin(a), y: x * Math.sin(a) + y * Math.cos(a) };
}

/** The room `w` by `h` takes up turned by `degrees`. */
export function turnedSize({ w, h }, degrees) {
  const a = (degrees * Math.PI) / 180;
  const [cos, sin] = [Math.abs(Math.cos(a)), Math.abs(Math.sin(a))];
  return { w: w * cos + h * sin, h: w * sin + h * cos };
}

/** A picture's look after `change`. What a crop leaves keeps its size:
 * `shown` is how wide the picture is now, in percent of the column (null when
 * that is not known). */
export function pictureAfter(now, change, shown = null) {
  const next = { ...now, ...change };
  next.crop = storedCrop(next.crop);
  const wide = shown ?? now.width;
  if ('crop' in change && wide) {
    const width = between(10, Math.round((wide * kept(next.crop).w) / kept(now.crop).w), 100);
    // An uncropped picture of its own size stays that.
    if (now.width || width !== wide) next.width = width;
  }
  return next;
}

/** A free-layout frame that holds a picture alone, after the picture's look
 * went from `now` to `next`: as large as the picture then is, which keeps its
 * size, with what is left of it where it was. `own` is the picture's size
 * before it is turned, without its border, in tenths of a mm as the frame. */
export function frameAfter(frame, now, next, own) {
  const [before, after] = [kept(now.crop), kept(next.crop)];
  const whole = { w: own.w / before.w, h: own.h / before.h };
  const room = (look, part) => {
    const line = look.border?.width || 0;
    return turnedSize({ w: whole.w * part.w + line, h: whole.h * part.h + line }, look.rotate);
  };
  const [was, is] = [room(now, before), room(next, after)];
  const middle = (crop) => {
    const c = crop || NO_CROP;
    return { x: ((c.left - c.right) / 2000) * whole.w, y: ((c.top - c.bottom) / 2000) * whole.h };
  };
  const [m, n] = [middle(now.crop), middle(next.crop)];
  const moved = turnedBy({ x: n.x - m.x, y: n.y - m.y }, now.rotate);
  const { rect } = frame;
  const inset = frame.inset || 0;
  const w = is.w + 2 * inset;
  return {
    ...frame,
    rect: {
      x: Math.round(rect.x + rect.w / 2 + moved.x - w / 2),
      y: Math.round(rect.y + was.h / 2 + moved.y - is.h / 2),
      w: Math.round(w),
      h: Math.round(rect.h + is.h - was.h),
    },
  };
}
