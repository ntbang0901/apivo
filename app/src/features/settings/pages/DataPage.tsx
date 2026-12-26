import {
  Archive,
  ArrowRightLeft,
  Download,
  FolderOpen,
  PackageOpen,
  RotateCcw,
  Trash2,
  Upload,
} from 'lucide-react';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { runCommand } from '@/shell/registry';
import { useSession } from '@/state/session';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { NumberField } from '@/ui/TextField';
import { titleOf } from '../catalog';
import { Group, Line } from '../Line';
import { exportSettings, importSettings, resetSettings } from '../transfer';
import { useTypedNumber } from '../useTypedNumber';

export function DataPage() {
  const { app, workspace } = useSession();
  const open = (path: string) => attempt(t('Chưa mở được thư mục'), () => platform.reveal(path));
  return (
    <>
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
      {workspace && (
        <Group title={t('Xuất toàn bộ dữ liệu')}>
          <Line
            title={t('Sao lưu cả workspace')}
            hint={t(
              'File ZIP của s1post gồm mọi collection, môi trường và biến toàn cục. Giá trị bí mật, lịch sử, cookie và két không nằm trong file.',
            )}
          >
            <Button icon={Archive} onClick={() => runCommand('export.backup')}>
              {t('Sao lưu…')}
            </Button>
          </Line>
          <Line
            title={t('Data dump cho Postman')}
            hint={t('File ZIP theo cách Postman xuất toàn bộ dữ liệu, để đưa sang Postman.')}
          >
            <Button icon={PackageOpen} onClick={() => runCommand('export.dump')}>
              {t('Xuất…')}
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
      <Trash />
      <Datasets />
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
        {app && (
          <Line
            title={t('Nhật ký những lần app gặp lỗi')}
            hint={<span className="mono selectable">{app.logFile}</span>}
          >
            <Button icon={FolderOpen} onClick={() => void open(app.logFile)}>
              {t('Hiện')}
            </Button>
          </Line>
        )}
      </Group>
    </>
  );
}

function Datasets() {
  const saved = useSettings((settings) => settings.datasets.cacheGb);
  const size = useTypedNumber(saved, (cacheGb) => changeSettings({ datasets: { cacheGb } }));
  return (
    <Group title="Dataset">
      <Line
        of="datasets.cacheGb"
        hint={t('File dữ liệu được nạp vào đây để hỏi nhanh. Đầy thì bản lâu không dùng bị bỏ.')}
      >
        <NumberField
          label={titleOf('datasets.cacheGb')}
          showLabel={false}
          min={1}
          max={200}
          unit="GB"
          placeholder={String(saved)}
          {...size}
        />
      </Line>
    </Group>
  );
}

function Trash() {
  const { workspace } = useSession();
  const saved = useSettings((settings) => settings.trashDays);
  const days = useTypedNumber(saved, (trashDays) => changeSettings({ trashDays }));
  return (
    <Group title={t('Thùng rác')}>
      <Line
        of="trashDays"
        hint={t('Quá hạn thì bị xóa hẳn khi bạn mở một workspace. 0 là giữ mãi.')}
      >
        <NumberField
          label={titleOf('trashDays')}
          showLabel={false}
          max={3650}
          unit={t('ngày')}
          placeholder={String(saved)}
          {...days}
        />
      </Line>
      {workspace && (
        <Line title={t('Xem và lấy lại những thứ đã xóa')}>
          <Button icon={Trash2} onClick={() => runCommand('trash.open')}>
            {t('Mở thùng rác')}
          </Button>
        </Line>
      )}
    </Group>
  );
}
