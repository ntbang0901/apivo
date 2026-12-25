import type { TimingsView } from '@/engine/api';
import { t } from '@/i18n';

export interface Phase {
  id: 'dns' | 'tcp' | 'tls' | 'send' | 'wait' | 'download';
  name: string;
  ms: number;
}

/** Các chặng đã xảy ra, theo thứ tự. */
export function phasesOf({ dns, tcp, tls, send, wait, download }: TimingsView): Phase[] {
  const all = [
    { id: 'dns', name: t('Tìm địa chỉ (DNS)'), ms: dns },
    { id: 'tcp', name: t('Nối tới server (TCP)'), ms: tcp },
    { id: 'tls', name: t('Bắt tay TLS'), ms: tls },
    { id: 'send', name: t('Gửi request'), ms: send },
    { id: 'wait', name: t('Chờ server xử lý'), ms: wait },
    { id: 'download', name: t('Nhận response'), ms: download },
  ] as const;
  return all.flatMap(({ ms, ...phase }) => (ms === null ? [] : { ...phase, ms }));
}

/** Chặng lâu nhất. `null` khi mọi chặng đều nhanh tới mức không đáng nói. */
export function slowestOf(phases: Phase[]): Phase | null {
  const [slowest] = phases.toSorted((a, b) => b.ms - a.ms);
  return slowest && slowest.ms >= 1 ? slowest : null;
}
