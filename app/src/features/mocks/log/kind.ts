import type { CallRecord } from '@/engine/api';
import { t } from '@/i18n';

/** Dòng code in ra hay đổi state, không phải một lời gọi. */
export const isNote = (row: CallRecord): boolean => row.kind === 'script' || row.kind === 'state';

export const noteLabel = (row: CallRecord): string =>
  row.kind === 'state' ? t('State') : row.method === 'test' ? t('Test') : t('Code');

export const noteText = (row: CallRecord): string =>
  [row.kind === 'state' || row.method === 'error' ? row.method : '', row.path, row.note ?? '']
    .filter(Boolean)
    .join(' ');
