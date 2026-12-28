import { formatNumber, t } from '@/i18n';

export function kindName(kind: string): string {
  const names: Record<string, string> = {
    integer: t('integer'),
    number: t('number'),
    text: t('text'),
    boolean: t('boolean'),
    json: 'JSON',
  };
  return names[kind] ?? kind;
}

export const rowCount = (rows: number): string =>
  t('{count} {count:row|rows}', { count: formatNumber(rows) });
