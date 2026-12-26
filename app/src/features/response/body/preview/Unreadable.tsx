import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';

/** Ảnh, tiếng, phim hay tài liệu mà máy này không mở được. */
export function Unreadable({ title }: { title: string }) {
  return (
    <EmptyState title={title}>
      {t('File có thể đã hỏng, hoặc là định dạng mà máy này không đọc được.')}
    </EmptyState>
  );
}
