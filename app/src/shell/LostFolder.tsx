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
            {t('Đóng workspace')}
          </Button>
          <Button size="sm" variant="primary" onClick={() => void locate(workspace)}>
            {t('Tìm lại thư mục…')}
          </Button>
        </>
      }
    >
      {t(
        'Không thấy thư mục {path}. Có thể nó đã bị dời đi hoặc đổi tên. Chữ bạn đang gõ vẫn được giữ trên máy này.',
        {
          path: workspace.path,
        },
      )}
    </Banner>
  );
}
