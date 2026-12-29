import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { UpdatePanel } from './UpdatePanel';

/** Closing while downloading keeps downloading, and the title bar button shows progress. */
export function UpdateDialog({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title={t('App updates')} size="md" flush onClose={onClose}>
      <UpdatePanel bare />
    </Dialog>
  );
}
