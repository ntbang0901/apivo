import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';

/** An image, audio, video or document this machine cannot open. */
export function Unreadable({ title }: { title: string }) {
  return (
    <EmptyState title={title}>
      {t("The file may be corrupted, or in a format this machine can't read.")}
    </EmptyState>
  );
}
