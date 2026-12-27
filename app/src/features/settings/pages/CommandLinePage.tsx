import { Copy, Download, RefreshCw, SquareTerminal, Trash2 } from 'lucide-react';
import { useEffect } from 'react';
import { COMMAND } from '@/brand/name';
import type { CommandLineInfo } from '@/engine/api';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Banner } from '@/ui/Notice';
import { check, install, remove, useCommandLine } from '../commandLine';
import { Block, Group, Line } from '../Line';
import styles from './pages.module.css';

const EXAMPLES: { command: string; what: () => string }[] = [
  {
    command: `${COMMAND} open .`,
    what: () => t('Mở thư mục đang đứng bằng app. “{cli} .” là cách gõ ngắn hơn.'),
  },
  {
    command: `${COMMAND} send https://example.com`,
    what: () => t('Gửi một request rồi in response ra.'),
  },
  {
    command: `${COMMAND} run collection.json`,
    what: () =>
      t(
        'Chạy một file collection của Postman. Có test hỏng thì lệnh báo lỗi, nên dùng được trong CI.',
      ),
  },
  { command: `${COMMAND} --help`, what: () => t('Xem hết các lệnh và tùy chọn.') },
];

export function CommandLinePage() {
  const info = useCommandLine((state) => state.info);
  useEffect(() => {
    if (useCommandLine.getState().info === undefined) void check();
  }, []);
  return (
    <>
      <p>{t('Gửi request, chạy collection và mở workspace ngay trong terminal.')}</p>
      <Group>
        <Line title={t('Lệnh {cli} cho terminal')} hint={describe(info)}>
          <Actions info={info} />
        </Line>
        {info?.fix && info.state !== 'absent' && <Fix command={info.fix} />}
      </Group>
      <Group title={t('Vài lệnh để bắt đầu')}>
        {EXAMPLES.map(({ command, what }) => (
          <Line key={command} title={command} hint={what()} mono>
            <IconButton
              label={t('Gõ sẵn vào terminal: {command}', { command })}
              icon={SquareTerminal}
              onClick={() => typeInTerminal(command)}
            />
            <IconButton
              label={t('Sao chép: {command}', { command })}
              icon={Copy}
              onClick={() => void copyText(command)}
            />
          </Line>
        ))}
      </Group>
    </>
  );
}

function describe(info: CommandLineInfo | null | undefined): string {
  if (info === undefined) return t('Đang hỏi terminal của bạn…');
  if (info === null) {
    return t('Bản đang chạy không kèm lệnh {cli} để cài.');
  }
  const { state, path, target } = info;
  switch (state) {
    case 'absent':
      return t(
        'Sẽ đặt ở {path}, không cần mật khẩu. Terminal nằm trong app thì đã có sẵn lệnh này.',
        { path },
      );
    case 'ready':
      return t('Đã cài ở {path}. Cập nhật app thì lệnh cũng mới theo.', { path });
    case 'stale':
      return t('Lệnh ở {path} đang trỏ tới một bản app khác: {target}', {
        path,
        target: target ?? '',
      });
    case 'foreign':
      return t(
        'Đã có một lệnh cùng tên ở {path}, không phải do app đặt nên app không đụng vào nó.',
        {
          path,
        },
      );
  }
}

function Actions({ info }: { info: CommandLineInfo | null | undefined }) {
  const isBusy = useCommandLine((state) => state.isBusy);
  if (info === null) return null;
  const again = (
    <Button icon={RefreshCw} busy={isBusy} onClick={() => void check()}>
      {t('Kiểm tra lại')}
    </Button>
  );
  switch (info?.state) {
    case 'absent':
      return (
        <Button variant="primary" icon={Download} busy={isBusy} onClick={() => void install()}>
          {t('Cài')}
        </Button>
      );
    case 'stale':
      return (
        <>
          <Button variant="primary" icon={Download} busy={isBusy} onClick={() => void install()}>
            {t('Cập nhật')}
          </Button>
          <Button icon={Trash2} disabled={isBusy} onClick={() => void remove()}>
            {t('Gỡ')}
          </Button>
        </>
      );
    case 'ready':
      return (
        <Button icon={Trash2} busy={isBusy} onClick={() => void remove()}>
          {t('Gỡ')}
        </Button>
      );
    default:
      return again;
  }
}

/** Lệnh đã đặt xong nhưng shell của người dùng chưa tìm ở thư mục đó. */
function Fix({ command }: { command: string }) {
  const isBusy = useCommandLine((state) => state.isBusy);
  return (
    <Block title={t('Lệnh {cli} cho terminal')}>
      <Banner kind="warn">
        <div className={styles.fix}>
          {t(
            'Terminal của bạn chưa tìm lệnh ở thư mục này. Chạy lệnh dưới đây một lần rồi mở terminal mới.',
          )}
          <span className={styles.command}>
            <code className="mono selectable">{command}</code>
            <IconButton
              label={t('Sao chép lệnh sửa')}
              icon={Copy}
              size="sm"
              onClick={() => void copyText(command)}
            />
          </span>
          <span className={styles.steps}>
            <Button size="sm" icon={SquareTerminal} onClick={() => typeInTerminal(command)}>
              {t('Gõ sẵn vào terminal')}
            </Button>
            <Button size="sm" icon={RefreshCw} busy={isBusy} onClick={() => void check()}>
              {t('Kiểm tra lại')}
            </Button>
          </span>
        </div>
      </Banner>
    </Block>
  );
}
