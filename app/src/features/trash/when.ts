import type { Kind, TrashItem } from '@/engine/api';
import { formatDate, t } from '@/i18n';
import { kindTitle } from '@/shell/kinds';
import { isItem } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';

const DAY = 24 * 60 * 60 * 1000;

export const formatDay = (at: number) =>
  formatDate(at, { day: '2-digit', month: '2-digit', year: 'numeric' });

export const formatMoment = (at: number) =>
  formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });

/** Bao lâu nữa thì tự xóa hẳn. */
export function timeLeft({ expiresAt }: TrashItem, now = Date.now()): string {
  if (expiresAt === null) return t('Giữ mãi');
  // Thùng rác chỉ được dọn khi mở workspace, nên thứ đã quá hạn vẫn còn ở đây tới lúc đó.
  if (expiresAt <= now) return t('Lần mở app tới');
  return t('Còn {count} ngày', { count: Math.ceil((expiresAt - now) / DAY) });
}

export function kindName(kind: Kind): string {
  if (kind === 'collection') return 'Collection';
  if (kind === 'folder') return 'Folder';
  if (kind === 'dataset') return 'Dataset';
  if (kind === 'mock') return 'Mock';
  return isItem(kind) ? kindTitle(kind) : t('Môi trường§một cái');
}

/** Vì sao đồng bộ cất nó đi. `null` khi người dùng tự xóa. */
export function removedWhy({ reason }: TrashItem): string | null {
  if (!reason) return null;
  if (reason.why === 'unseen') return t('Không còn quyền xem');
  return reason.by ? t('{name} xóa trên server', { name: reason.by }) : t('Đã xóa trên server');
}

/** Workspace rồi tới các cấp từng chứa nó. */
export const oldPlace = ({ workspaceName, trail }: TrashItem): string =>
  [workspaceName, ...trail.map(namedOr)].join(' / ');
