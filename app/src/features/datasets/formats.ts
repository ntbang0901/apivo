import type { DatasetFormat } from '@/engine/api';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast } from '@/ui/toast';

/** The formats that can be written; the extension equals `value`. */
export const FORMATS: { value: DatasetFormat; label: string }[] = [
  { value: 'csv', label: 'CSV' },
  { value: 'json', label: 'JSON' },
  { value: 'ndjson', label: 'NDJSON' },
  { value: 'sql', label: 'SQL INSERT' },
];

/** If the user types another extension in the save dialog, that extension wins. */
export const formatOf = (path: string, chosen: DatasetFormat): DatasetFormat => {
  const end = path.split('.').pop()?.toLowerCase();
  return FORMATS.find(({ value }) => value === end)?.value ?? chosen;
};

export const tellWritten = (rows: number, path: string): void => {
  toast(t('Exported {count} {count:row|rows}', { count: rows }), {
    description: path,
    action: { label: t('Show file'), run: () => void platform.reveal(path) },
  });
};
