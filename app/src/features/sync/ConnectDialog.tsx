import { type ReactNode, useRef, useState } from 'react';
import { LINK_SCHEME } from '@/brand/name';
import type { MovedServer, Peeked, ServerView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { openSyncView } from './actions';
import styles from './sync.module.css';
import { WorkspaceStep } from './WorkspaceStep';

/** Đăng nhập lại một server đã biết, không cần link mời. */
export interface Known {
  address: string;
  pin: string | null;
  login: string;
}

/** Hộp nối với server: địa chỉ, đăng nhập, rồi chọn workspace. `invite` là link người dùng vừa dán. */
export function openConnect(invite = ''): Promise<unknown> {
  return openDialog((close) => <Connect invite={invite} close={close} />);
}

export function openSignIn(known: Known): Promise<unknown> {
  return openDialog((close) => <Connect invite="" known={known} close={close} />);
}

type Step =
  | { at: 'server' }
  | {
      at: 'login';
      server: Pick<Peeked, 'address' | 'pin'>;
      known: string | null;
      moved: MovedServer | null;
    }
  | { at: 'workspace'; server: ServerView };

/** Vân tay chia thành từng cặp, để so bằng mắt. */
const grouped = (pin: string) => pin.match(/.{1,4}/g)?.join(' ') ?? pin;

interface Props {
  invite: string;
  known?: Known;
  close: () => void;
}

function Connect({ invite, known, close }: Props) {
  const [step, setStep] = useState<Step>(
    known ? { at: 'login', server: known, known: null, moved: null } : { at: 'server' },
  );
  const [text, setText] = useState(invite);
  const [peeked, setPeeked] = useState<Peeked | null>(null);
  const [isSame, setSame] = useState(false);
  const [login, setLogin] = useState(known?.login ?? '');
  const [password, setPassword] = useState('');
  const [stay, setStay] = useState(true);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const secret = useRef<HTMLInputElement>(null);

  // Bước nào hỏng thì ở lại bước đó, chữ đã gõ còn nguyên.
  const attempt = async (work: () => Promise<void>) => {
    setBusy(true);
    setFailure(null);
    try {
      await work();
    } catch (error) {
      setFailure(errorMessage(error));
      // Đăng nhập hỏng thường là gõ sai mật khẩu: bôi đen sẵn để gõ lại là xong.
      secret.current?.select();
      secret.current?.focus();
    } finally {
      setBusy(false);
    }
  };
  const toLogin = (found: Peeked) =>
    setStep({ at: 'login', server: found, known: found.known, moved: found.moved });
  const look = () =>
    attempt(async () => {
      if (peeked) return toLogin(peeked);
      const found = await call('remote.peek', { text });
      if (found.unconfirmed) setPeeked(found);
      else toLogin(found);
    });
  const signIn = () =>
    attempt(async () => {
      if (step.at !== 'login') return;
      const { address, pin } = step.server;
      const server = await call('remote.signIn', { address, pin, login, password, stay });
      setPassword('');
      if (known) close();
      else setStep({ at: 'workspace', server });
    });

  const banner = failure && <Banner kind="error">{failure}</Banner>;
  if (step.at === 'workspace') {
    const done = () => {
      close();
      openSyncView();
    };
    return <WorkspaceStep server={step.server} done={done} close={close} />;
  }
  const frame = (props: {
    title: string;
    description: ReactNode;
    submitLabel: string;
    disabled: boolean;
    onSubmit: () => void;
    extra?: ReactNode;
    children: ReactNode;
  }) => (
    <Dialog
      title={props.title}
      description={props.description}
      size="md"
      submitLabel={props.submitLabel}
      submitDisabled={props.disabled}
      busy={busy}
      waiting={busy}
      extra={props.extra}
      onClose={close}
      onSubmit={props.onSubmit}
    >
      <div className={styles.form} data-step={step.at}>
        {props.children}
        {banner}
      </div>
    </Dialog>
  );
  if (step.at === 'server') {
    return frame({
      title: t('Đồng bộ với server'),
      description: t('Dán link mời mà chủ server đưa, hoặc gõ địa chỉ của server.'),
      submitLabel: t('Tiếp'),
      disabled: !text.trim() || (peeked !== null && !isSame),
      onSubmit: look,
      children: (
        <>
          <TextField
            label={t('Link mời hoặc địa chỉ')}
            mono
            data-first-focus
            placeholder={`${LINK_SCHEME}://server?at=…`}
            value={text}
            onChange={(next) => {
              setText(next);
              setPeeked(null);
              setSame(false);
            }}
          />
          {peeked?.pin && (
            <>
              <Banner kind="warn">
                {t(
                  'Chứng chỉ của server này do nó tự ký và địa chỉ không kèm vân tay. So dãy dưới đây với dòng vân tay server in ra lúc cài.',
                )}
              </Banner>
              <code className={styles.fingerprint}>{grouped(peeked.pin)}</code>
              <Checkbox label={t('Vân tay khớp')} checked={isSame} onChange={setSame} />
            </>
          )}
        </>
      ),
    });
  }
  return frame({
    title: t('Đăng nhập vào server'),
    description: step.known
      ? t('Server “{name}” đã có trên máy này.', { name: step.known })
      : t('Tài khoản do chủ server tạo cho bạn.'),
    submitLabel: t('Đăng nhập'),
    disabled: !login.trim() || !password,
    onSubmit: signIn,
    extra: !known && (
      <Button
        disabled={busy}
        onClick={() => {
          setFailure(null);
          setStep({ at: 'server' });
        }}
      >
        {t('Quay lại')}
      </Button>
    ),
    children: (
      <>
        <span className={styles.address}>{step.server.address}</span>
        {step.moved && (
          <Banner kind="warn">
            {t(
              'Nơi này tự nhận là server bạn đã thêm ở {from}, nhưng địa chỉ hay chứng chỉ đã khác. Chỉ đăng nhập khi chủ server báo cho bạn về việc đổi này.',
              { from: step.moved.from },
            )}
            {step.moved.workspaces.length > 0 && (
              <>
                {' '}
                {t('{names} sẽ đồng bộ với nơi này.', {
                  names: step.moved.workspaces.join(', '),
                })}
              </>
            )}
          </Banner>
        )}
        <TextField
          label={t('Tên đăng nhập')}
          value={login}
          data-first-focus={login ? undefined : true}
          onChange={setLogin}
        />
        <TextField
          label={t('Mật khẩu')}
          type="password"
          ref={secret}
          value={password}
          data-first-focus={login ? true : undefined}
          onChange={setPassword}
        />
        <Checkbox label={t('Giữ đăng nhập trên máy này')} checked={stay} onChange={setStay} />
      </>
    ),
  });
}
