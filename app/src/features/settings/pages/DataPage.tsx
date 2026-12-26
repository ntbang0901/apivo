import { FolderOpen } from 'lucide-react';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Group, Line } from '../Line';

export function DataPage() {
  const { app, workspace } = useSession();
  const open = (path: string) => attempt(t('Chưa mở được thư mục'), () => platform.reveal(path));
  return (
    <Group title={t('Dữ liệu nằm ở đâu')}>
      {workspace && (
        <Line
          title={t('Workspace này')}
          hint={<span className="mono selectable">{workspace.path}</span>}
        >
          <Button icon={FolderOpen} onClick={() => void open(workspace.path)}>
            {t('Hiện')}
          </Button>
        </Line>
      )}
      {app && (
        <Line
          title={t('Lịch sử, cookie, giá trị riêng và cài đặt')}
          hint={<span className="mono selectable">{app.dataDir}</span>}
        >
          <Button icon={FolderOpen} onClick={() => void open(app.dataDir)}>
            {t('Hiện')}
          </Button>
        </Line>
      )}
    </Group>
  );
}
