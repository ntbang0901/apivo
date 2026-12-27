import { formatNumber, t } from '@/i18n';

export function kindName(kind: string): string {
  const names: Record<string, string> = {
    integer: t('số nguyên'),
    number: t('số'),
    text: t('chữ'),
    boolean: t('đúng/sai'),
    json: 'JSON',
  };
  return names[kind] ?? kind;
}

export const rowCount = (rows: number): string => t('{count} dòng', { count: formatNumber(rows) });
