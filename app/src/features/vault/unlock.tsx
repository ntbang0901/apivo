import { useEffect, useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import styles from './dialogs.module.css';
import { changePassword } from './password';
import { resetVault } from './reset';

let asking: { answer: Promise<boolean>; close: (opened: boolean) => void } | null = null;

/** Dù bao nhiêu nơi cùng cần thì cũng chỉ hỏi mật khẩu một lần. `item` là mục đang cần. */
export function askToUnlock(item?: string): Promise<boolean> {
  if (asking) return asking.answer;
  let close: (opened: boolean) => void = () => {};
  const answer = openDialog<boolean>((done) => {
    close = done;
    return <Unlock item={item} close={done} />;
  }).then((opened) => {
    asking = null;
    return opened ?? false;
  });
  asking = { answer, close };
  return answer;
}

/** Nơi đang cần đã thôi cần, ví dụ lần gửi vừa bị hủy. */
export const stopAsking = (): void => asking?.close(false);

function Unlock({ item, close }: { item: string | undefined; close: (opened: boolean) => void }) {
  const [words, setWords] = useState('');
  const [recovery, setRecovery] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const isOpen = useVault(({ state }) => state?.locked === false);
  // Cửa sổ khác vừa mở két thì ở đây không còn gì để hỏi.
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ khi két vừa mở
  useEffect(() => {
    if (isOpen) close(true);
  }, [isOpen]);

  const submit = async () => {
    setBusy(true);
    try {
      await call('vault.unlock', { words, recovery });
      close(true);
      if (recovery) {
        toast(t('Đã mở két bằng mã khôi phục'), {
          kind: 'ok',
          description: t('Nên đặt mật khẩu mới để lần sau không phải dùng mã.'),
          action: { label: t('Đặt mật khẩu mới…'), run: () => void changePassword(words) },
          timeout: 20_000,
        });
      }
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  const change = (text: string) => {
    setWords(text);
    setProblem(null);
  };
  return (
    <Dialog
      title={t('Mở khóa két')}
      description={
        item === undefined
          ? undefined
          : t('Request đang chờ “{name}”. Mở khóa xong nó tự đi tiếp.', { name: item })
      }
      submitLabel={t('Mở khóa')}
      submitDisabled={!words.trim()}
      busy={busy}
      onClose={() => close(false)}
      onSubmit={() => void submit()}
    >
      {recovery ? (
        <TextField
          key="code"
          label={t('Mã khôi phục')}
          mono
          autoFocus
          value={words}
          onChange={change}
          error={problem}
          hint={t('Chữ hoa hay chữ thường, có gạch nối hay không đều được.')}
        />
      ) : (
        <TextField
          key="password"
          label={t('Mật khẩu của két')}
          type="password"
          autoFocus
          value={words}
          onChange={change}
          error={problem}
        />
      )}
      <button
        type="button"
        className={styles.link}
        onClick={() => {
          change('');
          setRecovery(!recovery);
        }}
      >
        {recovery ? t('Dùng mật khẩu') : t('Quên mật khẩu? Dùng mã khôi phục')}
      </button>
      {recovery && (
        <button
          type="button"
          className={styles.link}
          onClick={() => void resetVault().then((done) => done && close(true))}
        >
          {t('Mất cả mã khôi phục? Đặt lại két…')}
        </button>
      )}
    </Dialog>
  );
}
