import { formatNumber, t } from '@/i18n';
import { docOf } from '@/state/docs';
import { nameOf, nodeOf } from '@/state/tree';

/** Tên người dùng đang thấy trên tab và trong cây. */
export function titleOf({ id, name = '' }: { id: string; name?: string }): string {
  const known = name || docOf(id)?.doc.name || nodeOf(id)?.name || '';
  return nameOf({ id, name: known }) || t('Chưa đặt tên');
}

export function listed(ids: string[], most: number): string {
  const names = ids
    .slice(0, most)
    .map((id) => titleOf({ id }))
    .join(', ');
  const more = ids.length - most;
  return more > 0
    ? t('{names} và {count} phần tử khác', { names, count: formatNumber(more) })
    : names;
}
