import { Copy, ExternalLink } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { KeystoreSignInView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { askInTurn } from '@/features/parts/askInTurn';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { readKeystores, useKeystores } from '@/state/keystore';
import { withVault } from '@/state/vault';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import styles from './stores.module.css';

const open = new Map<string, Promise<boolean>>();

/** Đăng nhập một kết nối. Nhiều nơi cùng cần thì chỉ hiện một hộp. `false` khi người dùng thôi. */
export function signIn(store: string): Promise<boolean> {
  const current = open.get(store);
  if (current) return current;
  const answer = openDialog<boolean>((close) => <SignIn store={store} close={close} />).then(
    (done) => {
      open.delete(store);
      return done ?? false;
    },
  );
  open.set(store, answer);
  return answer;
}

/** Request đang đợi một kho: đăng nhập xong thì phần ruột tự cho đi tiếp. */
export function listenForSignIns(): void {
  askInTurn('signIn', ({ run, about }, reply) => {
    if (about.type !== 'signIn') return null;
    return (
      <SignIn
        store={about.store}
        item={about.item}
        // Đăng nhập xong thì không còn câu nào để trả lời.
        close={(done) => reply(done ? 'later' : 'deny')}
        later={run === null ? undefined : () => reply('later')}
      />
    );
  });
}

interface Props {
  store: string;
  /** Mục mà request đang chờ. */
  item?: string;
  close: (done: boolean) => void;
  later?: (() => void) | undefined;
}

function SignIn({ store, item, close, later }: Props) {
  const name = useKeystores(({ list }) => list?.find((one) => one.id === store)?.name ?? '');
  const event = useKeystores(({ signIns }) => signIns[store]);
  const [begun, setBegun] = useState<KeystoreSignInView | null>(null);
  const [typed, setTyped] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [round, setRound] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `round` tăng là bắt đầu lại
  useEffect(() => {
    let isGone = false;
    void readKeystores();
    useKeystores.setState(({ signIns }) => {
      const { [store]: _, ...rest } = signIns;
      return { signIns: rest };
    });
    setProblem(null);
    setBegun(null);
    void withVault(() => call('keystore.signIn', { id: store })).then(
      (view) => {
        if (isGone) return;
        if (!view) return close(false);
        setBegun(view);
        if (view.url) void platform.openExternal(view.url);
      },
      (error) => !isGone && setProblem(errorMessage(error)),
    );
    return () => {
      isGone = true;
    };
  }, [store, round]);

  const outcome = begun && event?.step === begun.step ? event : null;
  useEffect(() => {
    if (outcome?.state === 'done') close(true);
    if (outcome?.state === 'failed') setProblem(outcome.error);
  }, [outcome, close]);

  const step = begun?.step;
  const isTyped = step === 'code' || step === 'password' || step === 'token';
  const cancel = () => {
    void call('keystore.cancel', { id: store }).catch(() => {});
    close(false);
  };
  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      await call('keystore.answer', { id: store, value: typed });
      close(true);
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  const url = begun?.url;
  return (
    <Dialog
      title={t('Đăng nhập kho “{name}”', { name })}
      description={
        item === undefined
          ? undefined
          : t('Request đang chờ “{name}”. Đăng nhập xong nó tự đi tiếp.', { name: item })
      }
      onClose={cancel}
      onDismiss={later ?? cancel}
      onSubmit={isTyped ? () => void submit() : undefined}
      submitLabel={t('Đăng nhập')}
      submitDisabled={!typed.trim()}
      busy={busy}
      steady
      extra={
        <>
          {later && (
            <Button variant="ghost" onClick={later}>
              {t('Để sau')}
            </Button>
          )}
          {!isTyped && <Button onClick={cancel}>{t('Hủy')}</Button>}
        </>
      }
    >
      {problem && (
        <Banner
          kind="error"
          actions={
            !isTyped && (
              <Button size="sm" onClick={() => setRound(round + 1)}>
                {t('Thử lại')}
              </Button>
            )
          }
        >
          {problem}
        </Banner>
      )}
      {!begun && !problem && <p className={styles.words}>{t('Đang hỏi kho…')}</p>}
      {(step === 'browser' || step === 'device') && url && !problem && (
        <>
          <p className={styles.words}>
            {step === 'device'
              ? t(
                  'Trang của AWS đã mở trên trình duyệt. Xem mã ở đó có đúng mã dưới đây rồi xác nhận.',
                )
              : t('Trang đăng nhập đã mở trên trình duyệt. Đăng nhập xong thì quay lại đây.')}
          </p>
          {begun?.code && <div className={styles.code}>{begun.code}</div>}
          <div className={styles.row}>
            <Button icon={ExternalLink} onClick={() => void platform.openExternal(url)}>
              {t('Mở lại trang')}
            </Button>
            <Button icon={Copy} onClick={() => void copyText(url)}>
              {t('Chép địa chỉ')}
            </Button>
          </div>
        </>
      )}
      {isTyped && (
        <TextField
          key={step}
          label={
            step === 'code'
              ? t('Mã 6 số của thiết bị MFA')
              : step === 'password'
                ? t('Mật khẩu')
                : t('Token mới')
          }
          type={step === 'code' ? 'text' : 'password'}
          inputMode={step === 'code' ? 'numeric' : undefined}
          mono
          autoFocus
          value={typed}
          onChange={setTyped}
        />
      )}
    </Dialog>
  );
}
