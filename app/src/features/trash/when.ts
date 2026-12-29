import type { TrashItem } from '@/engine/api';
import { formatDate, t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';

export { kindName } from '@/features/parts/kindName';

const DAY = 24 * 60 * 60 * 1000;

export const formatDay = (at: number) =>
  formatDate(at, { day: '2-digit', month: '2-digit', year: 'numeric' });

export const formatMoment = (at: number) =>
  formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });

/** How long until purged. */
export function timeLeft({ expiresAt }: TrashItem, now = Date.now()): string {
  if (expiresAt === null) return t('Kept forever');
  // The trash is only cleaned when a workspace opens, so expired things stay until then.
  if (expiresAt <= now) return t('Next time the app opens');
  return t('In {count} {count:day|days}', { count: Math.ceil((expiresAt - now) / DAY) });
}

/** Why sync put it away. `null` when the user deleted it. */
export function removedWhy({ reason }: TrashItem): string | null {
  if (!reason) return null;
  if (reason.why === 'unseen') return t('You can no longer see it');
  return reason.by
    ? t('{name} deleted it on the server', { name: reason.by })
    : t('Deleted on the server');
}

/** The workspace, then the levels that held it. */
export const oldPlace = ({ workspaceName, trail }: TrashItem): string =>
  [workspaceName, ...trail.map(namedOr)].join(' / ');
