import { Copy, ExternalLink, Logs, RotateCw } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import type { LoginStep, LoginView } from '@/engine/api';
import { errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { showArea } from '@/shell/areas';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { TextField } from '@/ui/TextField';
import { useNow } from './Life';
import styles from './LoginDialog.module.css';
import { answerLogin, openLogin, openPage, useLogins } from './logins';

/** Kết quả của hộp thoại. `again` là người dùng muốn làm lại từ đầu. */
export type Ending = LoginView | 'again';

interface Props {
  id: string;
  close: (ending?: Ending) => void;
}

/** Chờ người dùng đăng nhập xong. Tự đóng khi có token. */
export function LoginDialog({ id, close }: Props) {
  const view = useLogins((state) => state.views[id]);
  useEffect(() => {
    if (view?.state === 'done' || view?.state === 'cancelled') close(view);
  }, [view, close]);
  if (!view) return null;
  if (view.state === 'failed') return <Broken view={view} close={close} />;
  if (view.step?.type === 'device') {
    return <Device step={view.step} view={view} onClose={() => close()} />;
  }
  if (view.step) return <Browser step={view.step} view={view} onClose={() => close()} />;
  return null;
}

function Broken({ view, close }: { view: LoginView; close: Props['close'] }) {
  const inspect = () => {
    close(view);
    showArea('drawer', 'console');
  };
  return (
    <Dialog
      title={t('Chưa lấy được token')}
      onClose={() => close(view)}
      extra={
        <>
          <Button icon={RotateCw} variant="primary" onClick={() => close('again')}>
            {t('Đăng nhập lại')}
          </Button>
          <Button icon={Logs} onClick={inspect}>
            {t('Xem trong console')}
          </Button>
        </>
      }
    >
      <Banner kind="error">
        <span className="selectable">{sentence(view.error ?? t('Không rõ lý do'))}</span>
      </Banner>
    </Dialog>
  );
}

interface StepProps<T> {
  step: Extract<LoginStep, { type: T }>;
  view: LoginView;
  onClose: () => void;
}

function Browser({ step, view, onClose }: StepProps<'browser'>) {
  const [address, setAddress] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  const busy = view.state === 'exchanging';
  const inWindow = !step.listens && platform.openAuthWindow !== undefined;
  const submit = async () => {
    setProblem(null);
    try {
      await answerLogin(view.id, address);
    } catch (error) {
      setProblem(sentence(errorMessage(error)));
    }
  };
  return (
    <Dialog
      title={t('Đăng nhập để lấy token')}
      size="md"
      steady
      submitLabel={t('Dùng địa chỉ này')}
      submitDisabled={!address.trim()}
      busy={busy}
      onClose={onClose}
      onSubmit={() => void submit()}
    >
      <p>
        {step.listens
          ? t('Trang đăng nhập đã mở trên trình duyệt. Đăng nhập xong ở đó thì app tự nhận token.')
          : inWindow
            ? t('Đăng nhập trong cửa sổ vừa mở. Xong thì app tự nhận token.')
            : t(
                'Trang đăng nhập đã mở trên trình duyệt. Callback URL này không ở máy bạn nên app không tự nhận được, hãy dán địa chỉ vào ô bên dưới.',
              )}
      </p>
      <div className={styles.actions}>
        <Button
          icon={ExternalLink}
          onClick={() => openLogin(view.id, step)}
          {...(step.listens || inWindow ? { 'data-first-focus': true } : {})}
        >
          {t('Mở lại trang đăng nhập')}
        </Button>
        <Button icon={Copy} onClick={() => void copyText(step.url, t('Đã chép địa chỉ'))}>
          {t('Chép địa chỉ')}
        </Button>
      </div>
      <Status view={view} />
      {view.notice && sentence(view.notice) !== problem && (
        <Banner kind="warn">{sentence(view.notice)}</Banner>
      )}
      <TextField
        label={t('Dán địa chỉ sau khi đăng nhập')}
        hint={t(
          'Dùng khi đăng nhập xong mà trình duyệt đứng ở một trang trống hoặc báo lỗi. Chép cả dòng trên thanh địa chỉ của nó.',
        )}
        mono
        value={address}
        onChange={(text) => {
          setAddress(text);
          setProblem(null);
        }}
        error={problem}
        placeholder={`${step.callback}?code=…`}
      />
    </Dialog>
  );
}

function Device({ step, view, onClose }: StepProps<'device'>) {
  return (
    <Dialog title={t('Nhập mã để đăng nhập')} size="md" steady onClose={onClose}>
      <p>
        {t('Mở trang này trên máy nào cũng được, rồi nhập mã bên dưới.')}{' '}
        <span className="selectable mono">{step.page}</span>
      </p>
      <output className={styles.code} aria-label={t('Mã thiết bị')}>
        {step.code}
      </output>
      <div className={styles.actions}>
        <Button
          variant="primary"
          icon={ExternalLink}
          data-first-focus
          onClick={() => openPage(step.filledPage ?? step.page)}
        >
          {t('Mở trang đăng nhập')}
        </Button>
        <Button icon={Copy} onClick={() => void copyText(step.code, t('Đã chép mã'))}>
          {t('Chép mã')}
        </Button>
      </div>
      <Status view={view}>
        <Button onClick={onClose}>{t('Hủy')}</Button>
      </Status>
    </Dialog>
  );
}

/** Đang chờ gì, và chờ tới bao giờ. */
function Status({ view: { state, until }, children }: { view: LoginView; children?: ReactNode }) {
  const left = Math.max(0, Math.ceil(((until ?? 0) - useNow()) / 1000));
  const clock = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
  return (
    <div className={styles.status}>
      <Spinner size={14} />
      <span role="status">
        {state === 'exchanging' ? t('Đã đăng nhập, đang lấy token') : t('Đang chờ bạn đăng nhập')}
      </span>
      {state === 'waiting' && until !== null && (
        <span className={styles.clock}>{t('còn {time}', { time: clock })}</span>
      )}
      {children && <div className={styles.end}>{children}</div>}
    </div>
  );
}
