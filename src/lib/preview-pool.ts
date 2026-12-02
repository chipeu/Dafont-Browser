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
      invoke<string>('catalog_preview', { url }).then(data => {
        if (signal.aborted) { cancel(); return; }
        cache.set(url, data);
        while (cache.size > 24 || [...cache.values()].reduce((sum, item) => sum + item.length, 0) > 3 * 1024 * 1024) cache.delete(cache.keys().next().value!);
        resolve(data);
      }, reject).finally(() => { active--; drain(); });
    } };
    const abort = () => { const index = queue.indexOf(job); if (index >= 0) queue.splice(index, 1); cancel(); };
    signal.addEventListener('abort', abort, { once: true });
    queue.push(job); drain();
  });
}
