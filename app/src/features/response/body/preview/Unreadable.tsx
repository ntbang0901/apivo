import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';

/** Ảnh, tiếng, phim hay tài liệu mà máy này không mở được. */
export function Unreadable({ title }: { title: string }) {
  return (
    <EmptyState title={title}>
      {t("The file may be corrupted, or in a format this machine can't read.")}
    </EmptyState>
  );
}
