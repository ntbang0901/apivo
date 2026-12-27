import { Copy } from 'lucide-react';
import { useState } from 'react';
import { VAULT_PASSWORD_VARIABLE } from '@/brand/name';
import type { RunCommandGap } from '@/engine/api';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { Waiting } from '@/features/parts/Waiting';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { environmentOf } from '../start';
import type { RunState } from '../tab';
import styles from './CommandDialog.module.css';

export function openCommand(state: RunState): void {
  void openDialog((close) => <CommandDialog state={state} onClose={() => close()} />);
}

/** Lệnh chạy đúng những gì đang chọn từ dòng lệnh, và những điều nó làm khác với app. */
function CommandDialog({ state, onClose }: { state: RunState; onClose: () => void }) {
  const { targets, config } = state;
  const [junit, setJunit] = useState(false);
  const environment = environmentOf(config);
  const { value, problem } = useLoaded(String(junit), () =>
    call('run.command', { targets, config, junit, ...(environment ? { environment } : {}) }),
  );
  return (
    <Dialog
      title={t('Lệnh cho CI')}
      description={t('Chạy cùng những request này từ dòng lệnh, đọc thẳng file của workspace.')}
      size="md"
      onClose={onClose}
      extra={<Checkbox label={t('Ghi thêm báo cáo JUnit')} checked={junit} onChange={setJunit} />}
    >
      {!value && !problem && <Waiting />}
      {problem && <Banner kind="error">{sentence(problem)}</Banner>}
      {value && (
        <>
          <div className={styles.box}>
            <pre className="selectable">{value.command}</pre>
            <Button
              variant="primary"
              size="sm"
              icon={Copy}
              data-first-focus
              onClick={() => void copyText(value.command)}
            >
              {t('Sao chép')}
            </Button>
          </div>
          <p className={styles.folder}>
            {t('Chạy trong thư mục workspace: {folder}', { folder: value.folder })}
          </p>
          {value.gaps.length > 0 && (
            <ul className={styles.gaps}>
              {value.gaps.map((gap) => (
                <li key={gap.kind}>{gapText(gap)}</li>
              ))}
            </ul>
          )}
        </>
      )}
    </Dialog>
  );
}

function vaultText({ names, unlisted }: Extract<RunCommandGap, { kind: 'vault' }>): string {
  const listed = names.length
    ? t(
        'Máy chạy cần két có các mục: {names}. Thêm bằng {cli} secret create, mở bằng biến môi trường {variable}. Không muốn mang két theo thì đổi sang biến bí mật.',
        { names: names.join(', '), variable: VAULT_PASSWORD_VARIABLE },
      )
    : t('Máy chạy cần két của nó, mở bằng biến môi trường {variable}.', {
        variable: VAULT_PASSWORD_VARIABLE,
      });
  if (!unlisted) return listed;
  return `${listed} ${t('Script còn dùng những mục mà tên chỉ ghép được lúc chạy, nên chưa kể được ở đây.')}`;
}

function gapText(gap: RunCommandGap): string {
  switch (gap.kind) {
    case 'secrets':
      return t(
        'Đặt biến môi trường trên máy chạy trước: {names}. Giá trị bí mật không có trong file.',
        {
          names: gap.variables.join(', '),
        },
      );
    case 'localValues':
      return t(
        'Dòng lệnh dùng giá trị trong file, không thấy giá trị riêng trên máy này của: {names}.',
        {
          names: gap.variables.join(', '),
        },
      );
    case 'questions':
      return t(
        'Đặt câu trả lời vào biến môi trường trên máy chạy trước: {names}. Câu trả lời không nằm trong lệnh.',
        {
          names: gap.variables.map((variable, at) => `${variable} (${gap.names[at]})`).join(', '),
        },
      );
    case 'presets':
      return t(
        'Câu có sẵn giá trị thì máy chạy dùng giá trị đó, dù trong app bạn đã gõ khác: {names}. Muốn đổi thì thêm --answer vào lệnh.',
        { names: gap.names.join(', ') },
      );
    case 'vault':
      return vaultText(gap);
    case 'vaultScripts':
      return t(
        'Cờ --allow-vault-scripts cho mọi script trong lần chạy đọc két. Chỉ giữ nó khi bạn tin các script đó.',
      );
    case 'aws':
      return t('Máy chạy cần profile AWS trong ~/.aws: {names}.', {
        names: gap.profiles.join(', '),
      });
    case 'logins':
      return t(
        'Những request này phải có người đăng nhập trên trình duyệt nên máy chạy không tự lấy token được: {names}. Đổi sang Client Credentials hoặc Lấy từ request đăng nhập.',
        { names: gap.requests.join(', ') },
      );
    case 'together':
      return t('Phần chạy cùng lúc trong một vòng chỉ có tác dụng khi lưu thành cách chạy có tên.');
    case 'split':
      return t('Mỗi collection một lệnh, nên biến không truyền từ collection trước sang sau.');
    case 'cookies':
      return t('Cookie đang có trong app không theo sang, lệnh bắt đầu với kho cookie trống.');
    case 'proxy':
      return t('Proxy đặt trong app không theo sang. Thêm --proxy nếu máy chạy cần.');
    case 'certificates':
      return t('Chứng chỉ client đặt trong app không theo sang. Thêm --ssl-client-cert nếu cần.');
    case 'dataOutside':
      return t('File dữ liệu nằm ngoài workspace, nên máy khác sẽ không có file đó.');
  }
}
