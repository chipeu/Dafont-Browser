import { invoke } from '@tauri-apps/api/core';
const cache = new Map<string, string>();
type Job = { run: () => void; signal: AbortSignal; cancel: () => void };
const queue: Job[] = [];
let active = 0;
function drain() {
  while (active < 4 && queue.length) {
    const job = queue.shift()!;
    if (job.signal.aborted) { job.cancel(); continue; }
    active++; job.run();
  }
}
export function requestPreview(url: string, signal: AbortSignal): Promise<string> {
  if (signal.aborted) return Promise.reject(new DOMException('Cancelled', 'AbortError'));
  if (cache.has(url)) { const data = cache.get(url)!; cache.delete(url); cache.set(url, data); return Promise.resolve(data); }
  return new Promise((resolve, reject) => {
    const cancel = () => reject(new DOMException('Cancelled', 'AbortError'));
    const job: Job = { signal, cancel, run: () => {
      signal.removeEventListener('abort', abort);
      invoke<string>('catalog_preview', { url }).then(async data => {
        // Validate decoding as well as the server response: corrupt image bytes must fall back.
        const image = new Image(); image.src = data; await image.decode();
        if (!image.naturalWidth || !image.naturalHeight) throw new Error('Empty preview image');
        if (signal.aborted) { cancel(); return; }
        cache.set(url, data);
        while (cache.size > 24 || [...cache.values()].reduce((sum, item) => sum + item.length, 0) > 3 * 1024 * 1024) cache.delete(cache.keys().next().value!);
        resolve(data);
      }).catch(reject).finally(() => { active--; drain(); });
    } };
    const abort = () => { const index = queue.indexOf(job); if (index >= 0) queue.splice(index, 1); cancel(); };
    signal.addEventListener('abort', abort, { once: true });
    queue.push(job); drain();
  });
}

const fallbackPages = new Map<string, Promise<string[]>>();
export async function previewFallbacks(pageUrl: string, signal: AbortSignal) {
  if (signal.aborted) throw new DOMException('Cancelled', 'AbortError');
  let result = fallbackPages.get(pageUrl);
  if (!result) {
    result = invoke<string[]>('catalog_preview_fallbacks', { pageUrl }).then(urls => urls || []).catch(error => { fallbackPages.delete(pageUrl); throw error; });
    fallbackPages.set(pageUrl, result);
    while (fallbackPages.size > 24) fallbackPages.delete(fallbackPages.keys().next().value!);
  }
  const urls = await result;
  if (signal.aborted) throw new DOMException('Cancelled', 'AbortError');
  return urls;
}
