import { ArrowRightLeft, Download, FolderOpen, RotateCcw, Upload } from 'lucide-react';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { findCommand, runCommand } from '@/shell/registry';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Group, Line } from '../Line';
import { exportSettings, importSettings, resetSettings } from '../transfer';

export function DataPage() {
  const { app, workspace } = useSession();
  const open = (path: string) => attempt(t('Chưa mở được thư mục'), () => platform.reveal(path));
  return (
    <>
      {findCommand('import.migrate') && (
        <Group title={t('Dữ liệu từ app khác')}>
          <Line
            title={t('Chuyển từ Postman hay app khác')}
            hint={t('Nhận cả file ZIP mà Postman gửi khi bạn xuất toàn bộ dữ liệu.')}
          >
            <Button icon={ArrowRightLeft} onClick={() => runCommand('import.migrate')}>
              {t('Chuyển…')}
            </Button>
          </Line>
        </Group>
      )}
      <Group title={t('Cài đặt của app')}>
        <Line
          title={t('Mang sang máy khác')}
          hint={t('File không có mật khẩu proxy và mật khẩu chứng chỉ, sang máy mới phải gõ lại.')}
        >
          <Button icon={Download} onClick={() => void exportSettings()}>
            {t('Xuất cài đặt…')}
          </Button>
          <Button icon={Upload} onClick={() => void importSettings()}>
            {t('Nhập cài đặt…')}
          </Button>
        </Line>
        <Line title={t('Đưa mọi cài đặt về mặc định')}>
          <Button icon={RotateCcw} onClick={() => void resetSettings()}>
            {t('Đặt lại')}
          </Button>
        </Line>
      </Group>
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
    </>
  );
}
