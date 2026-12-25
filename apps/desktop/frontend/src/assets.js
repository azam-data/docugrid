// The report's stored pictures, as addresses the UI can show.
import { base64Url } from './dom.js';
import { call } from './ipc.js';

const pictures = new Map(); // asset -> promise of its address

/** The address of stored picture `asset`; null when there is none. */
export function assetUrl(asset) {
  if (!pictures.has(asset)) {
    pictures.set(
      asset,
      call('asset', { name: asset }).then((r) => {
        if (r.kind === 'image') return base64Url(r.data_base64, r.mime);
        pictures.delete(asset);
        return null;
      }),
    );
  }
  return pictures.get(asset);
}
