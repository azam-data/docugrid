// The only bridge to Rust: one `ipc` command carrying a typed JSON request.
// Answers never contain folder paths; files are picked in native dialogs.

let queue = Promise.resolve();

function invoke(request) {
  const tauri = globalThis.__TAURI__;
  if (!tauri || !tauri.core) {
    return Promise.resolve({ kind: 'error', message: 'The app core is not available.' });
  }
  return tauri.core
    .invoke('ipc', { request: JSON.stringify(request) })
    .then((text) => JSON.parse(text))
    .catch((err) => ({ kind: 'error', message: String(err) }));
}

/** Sends a request and resolves with the answer object. */
export function call(cmd, args = {}) {
  return invoke({ cmd, ...args });
}

/**
 * Sends requests one after another, in order (document edits must reach
 * Rust in the order they were made).
 */
export function callInOrder(cmd, args = {}) {
  const next = queue.then(() => call(cmd, args));
  queue = next.catch(() => undefined);
  return next;
}

/** Waits for every ordered request sent so far. */
export function settled() {
  return queue;
}

export async function appInfo() {
  const tauri = globalThis.__TAURI__;
  if (!tauri || !tauri.core) return null;
  try {
    return await tauri.core.invoke('app_info');
  } catch {
    return null;
  }
}
