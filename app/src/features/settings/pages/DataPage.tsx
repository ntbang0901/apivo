import { ArrowRightLeft, FolderOpen, Trash2 } from 'lucide-react';
import type { HistorySettings } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { findCommand, runCommand } from '@/shell/registry';
import { useSession } from '@/state/session';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { NumberField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { Group, Line, SwitchLine } from '../Line';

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
      <Group title={t('Lịch sử gửi')}>
        <SwitchLine>
          <Switch
            label={t('Ghi lại mỗi lần gửi')}
            hint={t('Chỉ nằm trên máy này. Giá trị bí mật được che trước khi ghi.')}
            checked={history.enabled}
            onChange={(enabled) => change({ enabled })}
          />
        </SwitchLine>
        <SwitchLine>
          <Switch
            label={t('Giữ cả response')}
            checked={history.saveResponses}
            disabled={!history.enabled}
            onChange={(saveResponses) => change({ saveResponses })}
          />
        </SwitchLine>
        <Line
          title={t('Số lần gửi được giữ')}
          hint={t('Cũ hơn thì tự xóa, trừ những lần đã ghim.')}
        >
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
