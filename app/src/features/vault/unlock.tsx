import { useEffect, useState } from 'react';
import { create } from 'zustand';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import styles from './dialogs.module.css';
import { changePassword } from './password';
import { resetVault } from './reset';

/** `later` là người dùng cất câu hỏi đi, chưa trả lời. */
type Unlocked = boolean | 'later';

interface Asking {
  answer: Promise<Unlocked>;
  close: (opened: boolean) => void;
  /** Chỉ các lần gửi đang chờ, không có việc nào của chính người dùng. */
  forSends: boolean;
}

let asking: Asking | null = null;

/** Cất đi được khi mọi nơi đang đợi đều có chỗ mở lại câu hỏi. */
const useWaitable = create(() => ({ canWait: false }));

/**
 * Dù bao nhiêu nơi cùng cần thì cũng chỉ hỏi mật khẩu một lần. `item` là mục đang cần, `canWait` là
 * câu hỏi cất đi được vì có chỗ mở lại.
 */
export function askToUnlock(item?: string, canWait = false): Promise<Unlocked> {
  if (asking) {
    asking.forSends &&= item !== undefined;
    if (!canWait) useWaitable.setState({ canWait });
    return asking.answer;
  }
  useWaitable.setState({ canWait });
  let close: (opened: boolean) => void = () => {};
  const answer = openDialog<Unlocked>((done) => {
    close = done;
    return <Unlock item={item} close={done} />;
  }).then((opened) => {
    asking = null;
    return opened ?? false;
  });
  asking = { answer, close, forSends: item !== undefined };
  return answer;
}

/** Không còn lần gửi nào chờ. Người dùng tự bấm mở khóa thì hộp vẫn ở lại. */
export function stopAsking(): void {
  if (asking?.forSends) asking.close(false);
}

interface Props {
  item: string | undefined;
  close: (opened: Unlocked) => void;
}

function Unlock({ item, close }: Props) {
  const canWait = useWaitable((state) => state.canWait);
  const later = canWait ? () => close('later') : undefined;
  const [words, setWords] = useState('');
  const [recovery, setRecovery] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Cửa sổ khác vừa mở két thì ở đây không còn gì để hỏi. Phải hỏi thẳng phần ruột: câu hỏi có thể
  // tới trước tin két vừa khóa, và bản đang giữ trong `useVault` lúc đó vẫn ghi là đang mở.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `close` luôn là của hộp này
  useEffect(() => {
    let isGone = false;
    const look = () =>
      void call('vault.state').then(
        ({ locked }) => !isGone && !locked && close(true),
        () => {},
      );
    look();
    const stops = [onEngine('vaultChanged', look), onEngine('resync', look)];
    return () => {
      isGone = true;
      for (const stop of stops) stop();
    };
  }, []);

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
      onDismiss={later}
      onSubmit={() => void submit()}
      steady={later !== undefined}
      extra={
        later && (
          <Button variant="ghost" onClick={later}>
            {t('Để sau')}
          </Button>
        )
      }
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
