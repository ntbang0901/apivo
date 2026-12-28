import { t } from '@/i18n';
import { closeWorkspace, useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { locate } from './workspaceActions';

/** Thư mục đang mở bị dời đi thì mọi việc đọc và ghi đều hỏng, nên phải nói ngay và chỉ cách sửa. */
export function LostFolder() {
  const { workspace, lost } = useSession();
  if (!workspace || !lost) return null;
  return (
    <Banner
      kind="error"
      actions={
        <>
          <Button size="sm" onClick={() => void closeWorkspace()}>
            {t('Close workspace')}
          </Button>
          <Button size="sm" variant="primary" onClick={() => void locate(workspace)}>
            {t('Locate folder…')}
          </Button>
        </>
      }
    >
      {t(
        "Can't find the folder {path}. It may have been moved or renamed. What you are typing is still kept on this machine.",
        {
          path: workspace.path,
        },
      )}
    </Banner>
  );
}
