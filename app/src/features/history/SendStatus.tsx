import type { HistoryEntry } from '@/engine/api';
import { t } from '@/i18n';
import { Badge, StatusBadge } from '@/ui/Labels';

/** Mã trạng thái, hoặc vì sao không có mã nào. */
export function SendStatus({ entry: { status, error } }: { entry: HistoryEntry }) {
  if (status !== null) return <StatusBadge status={status} />;
  return error === null ? (
    <Badge>{t('Đã hủy')}</Badge>
  ) : (
    <Badge tone="error" title={error}>
      {t('Có lỗi')}
    </Badge>
  );
}

export const statusWords = ({ status, error }: HistoryEntry): string =>
  status === null ? (error ?? t('Đã hủy')) : String(status);
