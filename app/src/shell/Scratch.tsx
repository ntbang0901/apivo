import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { runCommand } from './registry';
import { startCreating } from './workspaces';

/** Dải nhắc đang ở khu nháp, cùng những cách rời khỏi đó mà không mất gì. */
export function ScratchStrip({ onLeave }: { onLeave?: () => void }) {
  const run = (work: () => unknown) => () => {
    onLeave?.();
    void work();
  };
  return (
    <Banner
      actions={
        <>
          <Button size="sm" variant="primary" onClick={run(startCreating)}>
            {t('Tạo workspace từ đây…')}
          </Button>
          <Button size="sm" onClick={run(() => runCommand('workspace.absorb'))}>
            {t('Chuyển sang workspace có sẵn…')}
          </Button>
          <Button size="sm" variant="ghost" onClick={run(() => runCommand('export.backup'))}>
            {t('Xuất ra file…')}
          </Button>
        </>
      }
    >
      {t('Đang ở khu nháp, chỉ nằm trên máy này.')}
    </Banner>
  );
}

/** Thay cho phần cần một thư mục do người dùng chọn. */
export function ScratchOnly() {
  return (
    <Banner
      actions={
        <Button size="sm" variant="primary" onClick={() => void startCreating()}>
          {t('Tạo workspace từ đây…')}
        </Button>
      }
    >
      {t('Khu nháp không dùng được phần này. Hãy tạo workspace từ khu nháp trước.')}
    </Banner>
  );
}
