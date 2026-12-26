import type { ScanConfidence, ScanStatus, ScanValue } from '@/engine/api';
import { t } from '@/i18n';

export type Filter = 'open' | 'handled' | 'all';

/** Đã cất nhưng từng được commit thì vẫn còn việc phải làm: thu hồi khóa. */
export const needsAction = ({ status, committed }: ScanValue): boolean =>
  status === 'new' || (committed && status !== 'revoked' && status !== 'ignored');

const RANK: Record<ScanConfidence, number> = { certain: 3, high: 2, medium: 1, low: 0 };

export function confidenceName(confidence: ScanConfidence): string {
  switch (confidence) {
    case 'certain':
      return t('Chắc chắn');
    case 'high':
      return t('Khả năng cao');
    case 'medium':
      return t('Có thể');
    case 'low':
      return t('Nghi ngờ');
  }
}

export function statusName({ status, committed }: ScanValue): string {
  const names: Record<ScanStatus, () => string> = {
    new: () => t('Mới'),
    stored: () => (committed ? t('Đã cất, chưa thu hồi') : t('Đã cất')),
    revoked: () => t('Đã thu hồi'),
    ignored: () => t('Không phải bí mật'),
    accepted: () => (committed ? t('Chấp nhận, chưa thu hồi') : t('Chấp nhận để vậy')),
  };
  return names[status]();
}

/** Những dòng được hiện, việc gấp và chắc chắn đứng trước. */
export function shownValues(
  values: ScanValue[],
  { filter, query, names }: { filter: Filter; query: string; names: (value: ScanValue) => string },
): ScanValue[] {
  const wanted = query.trim().toLocaleLowerCase();
  const fits = (value: ScanValue) =>
    (filter === 'all' || needsAction(value) === (filter === 'open')) &&
    (!wanted ||
      `${value.label} ${value.rule} ${value.masked} ${names(value)}`
        .toLocaleLowerCase()
        .includes(wanted));
  return values
    .filter(fits)
    .toSorted(
      (a, b) =>
        Number(needsAction(b)) - Number(needsAction(a)) ||
        RANK[b.confidence] - RANK[a.confidence] ||
        b.lastSeen - a.lastSeen,
    );
}
