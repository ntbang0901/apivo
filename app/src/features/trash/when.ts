import type { TrashItem } from '@/engine/api';
import { formatDate, t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';

export { kindName } from '@/features/parts/kindName';

const DAY = 24 * 60 * 60 * 1000;

export const formatDay = (at: number) =>
  formatDate(at, { day: '2-digit', month: '2-digit', year: 'numeric' });

export const formatMoment = (at: number) =>
  formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });

/** Bao lâu nữa thì tự xóa hẳn. */
export function timeLeft({ expiresAt }: TrashItem, now = Date.now()): string {
  if (expiresAt === null) return t('Kept forever');
  // Thùng rác chỉ được dọn khi mở workspace, nên thứ đã quá hạn vẫn còn ở đây tới lúc đó.
  if (expiresAt <= now) return t('Next time the app opens');
  return t('In {count} {count:day|days}', { count: Math.ceil((expiresAt - now) / DAY) });
}

/** Vì sao đồng bộ cất nó đi. `null` khi người dùng tự xóa. */
export function removedWhy({ reason }: TrashItem): string | null {
  if (!reason) return null;
  if (reason.why === 'unseen') return t('You can no longer see it');
  return reason.by
    ? t('{name} deleted it on the server', { name: reason.by })
    : t('Deleted on the server');
}

/** Workspace rồi tới các cấp từng chứa nó. */
export const oldPlace = ({ workspaceName, trail }: TrashItem): string =>
  [workspaceName, ...trail.map(namedOr)].join(' / ');
