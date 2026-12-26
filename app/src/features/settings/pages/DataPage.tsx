import { Download, FolderOpen, RotateCcw, Trash2, Upload } from 'lucide-react';
import type { HistorySettings } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { NumberField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { FlagLine, Group, Line } from '../Line';
import { exportSettings, importSettings, resetSettings } from '../transfer';

export function DataPage() {
  const history = useSettings((settings) => settings.history);
  const { app, workspace } = useSession();
  const change = (some: Partial<HistorySettings>) =>
    changeSettings({ history: { ...history, ...some } });
  const clear = async () => {
    const ok = await confirm({
      title: t('Xóa lịch sử gửi?'),
      message: t('Mọi lần gửi của workspace này bị xóa khỏi máy, trừ những lần đã ghim.'),
      confirmLabel: t('Xóa lịch sử'),
      danger: true,
    });
    if (!ok) return;
    await attempt(t('Chưa xóa được lịch sử'), async () => {
      await call('history.clear');
      toast(t('Đã xóa lịch sử gửi'), { kind: 'ok' });
    });
  };
  const open = (path: string) => attempt(t('Chưa mở được thư mục'), () => platform.reveal(path));
  return (
    <>
      <Group title={t('Lịch sử gửi')}>
        <FlagLine
          of="history.enabled"
          hint={t('Chỉ nằm trên máy này. Giá trị bí mật được che trước khi ghi.')}
        />
        <FlagLine of="history.saveResponses" disabled={!history.enabled} />
        <Line of="history.keep" hint={t('Cũ hơn thì tự xóa, trừ những lần đã ghim.')}>
          <NumberField
            label={t('Số lần gửi được giữ')}
            showLabel={false}
            value={history.keep}
            onChange={(keep) => change({ keep: keep ?? 0 })}
          />
        </Line>
        <Line title={t('Xóa lịch sử của workspace này')}>
          <Button icon={Trash2} onClick={() => void clear()}>
            {t('Xóa…')}
          </Button>
        </Line>
      </Group>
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
