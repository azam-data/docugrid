// Shared app state: the last DocState from Rust, and simple events.
const listeners = new Map();

export const store = {
  state: null, // DocState from Rust
  overview: null, // last calc_overview
  pills: new Map(), // reference -> value | null
  fonts: [],
  workspace: 'document',
};

export function on(event, fn) {
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event).add(fn);
}

export function emit(event, payload) {
  for (const fn of listeners.get(event) || []) {
    try {
      fn(payload);
    } catch (err) {
      console.error(err);
    }
  }
}

export function setState(state) {
  if (!state) return;
  store.state = state;
  emit('state', state);
}

/** Picks the DocState out of any answer that carries one. */
export function absorb(resp) {
  if (!resp) return resp;
  if (resp.kind === 'state' || resp.kind === 'edited') setState(stripKind(resp));
  else if (resp.state) setState(resp.state);
  return resp;
}

function stripKind(resp) {
  const { kind, ...rest } = resp;
  return rest;
}

export const PALETTE = [
  '#111827', '#4B5563', '#1D4ED8', '#0E7490', '#047857', '#B45309', '#B91C1C', '#7C3AED',
  '#FFFFFF', '#FEF3C7', '#DCFCE7', '#DBEAFE', '#FCE7F3', '#E5E7EB', '#FDE68A', '#BFDBFE',
];
