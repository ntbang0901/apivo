import { useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { showCode } from './RecoveryCode';

const SHORTEST = 8;

const hasPassword = () => useVault.getState().state?.password ?? false;

/** Đặt mật khẩu lần đầu, hoặc đổi. `code` là mã khôi phục vừa dùng để mở két. */
export async function changePassword(code?: string): Promise<void> {
  const isFirst = !hasPassword();
  const made = await openDialog<string>((close) => (
    <PasswordDialog isFirst={isFirst} code={code} close={close} />
  ));
  if (made) await giveCode(made);
}

/** Lỡ tay đóng mất mã thì nói ngay, chứ không để tới lúc quên mật khẩu mới biết. */
async function giveCode(code: string): Promise<void> {
  if (await showCode(code)) return;
  toast(t('Bạn chưa cất mã khôi phục'), {
    kind: 'warn',
    description: t('Quên mật khẩu mà không có mã thì mọi giá trị trong két mất hẳn.'),
    action: { label: t('Tạo mã khôi phục mới…'), run: () => void renewCode() },
    timeout: 20_000,
  });
}

interface Props {
  isFirst: boolean;
  code: string | undefined;
  close: (code?: string) => void;
}

function PasswordDialog({ isFirst, code, close }: Props) {
  const [current, setCurrent] = useState('');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const asksCurrent = !isFirst && code === undefined;
  const isShort = password.length > 0 && [...password].length < SHORTEST;
  const isDifferent = again.length > 0 && again !== password;
  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      const now = isFirst ? {} : { current: code ?? current };
      close((await call('vault.setPassword', { password, ...now })).code);
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={isFirst ? t('Đặt mật khẩu cho két') : t('Đổi mật khẩu của két')}
      description={
        isFirst
          ? t(
              'Mỗi lần mở app phải gõ một lần. Két tự khóa lại khi lâu không dùng hoặc khi máy ngủ.',
            )
          : t('Mã khôi phục cũ sẽ hết dùng được, bạn nhận mã mới ngay sau đây.')
      }
      submitLabel={isFirst ? t('Đặt mật khẩu') : t('Đổi mật khẩu')}
      submitDisabled={
        !password || isShort || again !== password || (asksCurrent && !current.trim())
      }
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {asksCurrent && (
        <TextField
          label={t('Mật khẩu đang dùng, hoặc mã khôi phục')}
          type="password"
          value={current}
          onChange={setCurrent}
        />
      )}
      <TextField
        label={t('Mật khẩu mới')}
        type="password"
        value={password}
        onChange={setPassword}
        error={isShort ? t('Cần ít nhất {count} ký tự', { count: SHORTEST }) : null}
        autoComplete="new-password"
      />
      <TextField
        label={t('Gõ lại mật khẩu mới')}
        type="password"
        value={again}
        onChange={setAgain}
        error={isDifferent ? t('Hai lần gõ khác nhau') : null}
        autoComplete="new-password"
      />
    </Dialog>
  );
}

export async function removePassword(): Promise<void> {
  const done = await openDialog<true>((close) => (
    <ConfirmPassword
      title={t('Bỏ mật khẩu của két?')}
      description={t('Từ đó ai mở được app trên máy này là dùng được két.')}
      submitLabel={t('Bỏ mật khẩu')}
      danger
      run={async (current) => {
        await call('vault.clearPassword', { current });
        close(true);
      }}
      onClose={() => close()}
    />
  ));
  if (done) toast(t('Đã bỏ mật khẩu của két'), { kind: 'ok' });
}

export async function renewCode(): Promise<void> {
  const code = await openDialog<string>((close) => (
    <ConfirmPassword
      title={t('Tạo mã khôi phục mới')}
      description={t('Mã cũ hết dùng được ngay sau đó.')}
      submitLabel={t('Tạo mã')}
      run={async (current) => close((await call('vault.newCode', { current })).code)}
      onClose={() => close()}
    />
  ));
  if (code) await giveCode(code);
}

interface ConfirmProps {
  title: string;
  description: string;
  submitLabel: string;
  danger?: boolean;
  run: (current: string) => Promise<void>;
  onClose: () => void;
}

/** Két đang mở sẵn không có nghĩa người ngồi trước máy là chủ két. */
function ConfirmPassword({ run, ...dialog }: ConfirmProps) {
  const [current, setCurrent] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setBusy(true);
    try {
      await run(current);
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog {...dialog} submitDisabled={!current.trim()} busy={busy} onSubmit={() => void submit()}>
      <TextField
        label={t('Mật khẩu đang dùng, hoặc mã khôi phục')}
        type="password"
        value={current}
        onChange={(text) => {
          setCurrent(text);
          setProblem(null);
        }}
        error={problem}
      />
    </Dialog>
  );
}
