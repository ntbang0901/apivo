import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { UpdatePanel } from './UpdatePanel';

/** Đóng lúc đang tải thì việc tải vẫn chạy tiếp, nút trên thanh tiêu đề cho thấy tới đâu. */
export function UpdateDialog({ onClose }: { onClose: () => void }) {
  return (
    <Dialog title={t('Cập nhật app')} size="md" flush onClose={onClose}>
      <UpdatePanel bare />
    </Dialog>
  );
}
