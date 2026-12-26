import type { ContentKind } from '@/engine/api';

export interface BeautifyJob {
  kind: ContentKind;
  text: string;
  indent: string;
}

/** Bộ làm đẹp HTML, CSS, JavaScript viết bằng JavaScript nên chậm hơn hẳn bộ của phần ruột. */
export const MOST_BEAUTIFIED = 5 * 1024 * 1024;
const PATIENCE = 20_000;

/** `null` khi không làm được, lúc đó cứ hiện chữ gốc. */
export function beautify(job: BeautifyJob): Promise<string | null> {
  if (job.text.length > MOST_BEAUTIFIED) return Promise.resolve(null);
  const worker = new Worker(new URL('./beautify.worker.ts', import.meta.url), { type: 'module' });
  return new Promise<string | null>((resolve) => {
    setTimeout(() => resolve(null), PATIENCE);
    worker.onmessage = ({ data }: MessageEvent<string | null>) => resolve(data);
    worker.onerror = () => resolve(null);
    worker.postMessage(job);
  }).finally(() => worker.terminate());
}
