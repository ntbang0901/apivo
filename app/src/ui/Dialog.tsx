import { Dialog as Base } from '@base-ui/react/dialog';
import clsx from 'clsx';
import { X } from 'lucide-react';
import {
  type FocusEvent,
  type FormEvent,
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from 'react';
import { t } from '@/i18n';
import { Button, IconButton } from './Button';
import styles from './Dialog.module.css';
import { dismissing } from './dismiss';
import { actingElement } from './pressed';

interface Props {
  title: string;
  description?: ReactNode;
  onClose: () => void;
  /** Nút đóng ở góc và phím Escape làm việc này thay vì `onClose`, khi đóng lại chưa hẳn là hủy. */
  onDismiss?: (() => void) | undefined;
  /** Có `onSubmit` thì cả hộp là một form, Enter là bấm nút chính. */
  onSubmit?: (() => void) | undefined;
  submitLabel?: string;
  /** Chữ của nút đóng khi đóng lại chưa phải là hủy. */
  cancelLabel?: string;
  submitDisabled?: boolean;
  /**
   * Nút đáng được chọn chưa có hay đang khóa, ví dụ chờ nội dung hay đang ghi: bấm được rồi thì đưa
   * phím tới.
   */
  waiting?: boolean;
  danger?: boolean;
  busy?: boolean;
  /** Nút phụ nằm bên trái hàng nút. */
  extra?: ReactNode;
  size?: 'sm' | 'md' | 'lg' | 'full';
  /** Cao cố định, để danh sách bên trong dài ngắn thế nào thì hộp cũng đứng yên. */
  tall?: boolean;
  /** Bấm ra ngoài không đóng hộp, cho việc đang chờ mà đóng nhầm là phải làm lại từ đầu. */
  steady?: boolean;
  /** Nội dung tự lo lề, ví dụ một bảng tràn hết chiều ngang. */
  flush?: boolean;
  /** Phím gõ ở bất cứ đâu trong hộp, kể cả hàng nút và tiêu đề, là những chỗ `children` không nghe được. */
  onKeyDown?: ((event: KeyboardEvent) => void) | undefined;
  children?: ReactNode;
}

// Hộp chọn của Base UI có kèm một ô nhập ẩn, đưa phím vào đó là phím rơi ra ngoài hộp.
const FIELD = 'input:not([type="checkbox"], [type="hidden"], [aria-hidden]), textarea';

/**
 * Nơi nhận phím đầu tiên khi hộp vừa mở: chỗ mang `data-first-focus`, ô nhập đầu tiên, rồi tới nút
 * chính. Không để Base UI tự chọn, vì nó chọn nút đóng ở góc.
 */
function firstFocus(popup: HTMLElement | null, danger: boolean): HTMLElement | null {
  const find = (selector: string) => popup?.querySelector<HTMLElement>(selector) ?? null;
  return (
    find('[data-first-focus]') ??
    find(`[data-body] :is(${FIELD})`) ??
    find(danger ? '[data-cancel]' : '[type="submit"]:not(:disabled)') ??
    popup
  );
}

/** What opened each dialog, for the ones that one dialog opens right as it closes. */
const openers = new WeakMap<Element, Element | null>();

function stillThere(opener: Element | null): HTMLElement | null {
  let from: Element | null | undefined = opener;
  while (from && !from.isConnected) {
    const dialog: Element | null = from.closest('[data-dialog]');
    from = dialog && openers.get(dialog);
  }
  return from instanceof HTMLElement && from !== document.body ? from : null;
}

export function Dialog({
  title,
  description,
  onClose,
  onDismiss = onClose,
  onSubmit,
  submitLabel,
  cancelLabel,
  submitDisabled,
  waiting,
  danger = false,
  busy,
  extra,
  size = 'sm',
  tall = false,
  steady = false,
  flush,
  onKeyDown,
  children,
}: Props) {
  const popup = useRef<HTMLDivElement>(null);
  // Read before the content mounts: a field with `autoFocus` takes focus before Base UI looks, which
  // then remembers that field as the place to return to.
  const [opener] = useState(actingElement);
  useEffect(() => {
    if (popup.current) openers.set(popup.current, opener);
  }, [opener]);
  const returnTo = () => {
    const now = document.activeElement;
    const isElsewhere = now && now !== document.body && !popup.current?.contains(now);
    if (isElsewhere) return false;
    const target = stillThere(opener);
    if (!target) return true;
    // Base UI would take the focus from a dialog that opens in the same step, so look again first.
    queueMicrotask(() => {
      if (document.activeElement === document.body) target.focus({ preventScroll: true });
    });
    return false;
  };
  const notYet = submitDisabled || waiting;
  // Lúc hộp mở mà nút chính còn mờ hay chưa có thì chưa có gì nhận phím, đợi có rồi mới đưa tới.
  // Nút đang được chọn mà bị khóa thì trình duyệt bỏ phím ra ngoài hộp, cũng đưa lại như vậy.
  useEffect(() => {
    const at = document.activeElement;
    if (!notYet && (at === popup.current || at === document.body)) {
      firstFocus(popup.current, danger)?.focus();
    }
  }, [notYet, danger]);
  // Base UI chọn chỗ nhận phím rồi một khung hình sau mới đưa tới. Nút chính bấm được đúng trong
  // khoảng đó thì hộp vẫn giữ phím, Enter không làm gì. Đã đi đâu một lần thì thôi, để người dùng
  // còn bấm vào nền hộp được.
  const isSettled = useRef(false);
  const settle = (event: FocusEvent) => {
    if (event.target !== popup.current) isSettled.current = true;
    else if (!isSettled.current && !notYet) firstFocus(popup.current, danger)?.focus();
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    // Hộp thoại nằm trong cây React của nơi mở nó, đừng để form ngoài cũng nhận sự kiện này.
    event.stopPropagation();
    if (!submitDisabled && !busy) onSubmit?.();
  };
  const body = (
    <>
      <header className={styles.header}>
        <Base.Title className={styles.title}>{title}</Base.Title>
        <IconButton label={t('Close')} icon={X} size="sm" onClick={onDismiss} />
      </header>
      {description && (
        <Base.Description className={styles.description}>{description}</Base.Description>
      )}
      {children && (
        <div data-body={flush ? 'flush' : ''} className={clsx(styles.body, flush && styles.flush)}>
          {children}
        </div>
      )}
      {(onSubmit || extra) && (
        <footer className={styles.footer}>
          <div className={styles.extra}>{extra}</div>
          {onSubmit && (
            <>
              <Button data-cancel onClick={onClose}>
                {cancelLabel ?? t('Cancel')}
              </Button>
              <Button
                type="submit"
                variant={danger ? 'danger' : 'primary'}
                disabled={submitDisabled}
                busy={busy ?? false}
              >
                {submitLabel ?? t('Done')}
              </Button>
            </>
          )}
        </footer>
      )}
    </>
  );
  return (
    <Base.Root open onOpenChange={dismissing(onDismiss)} disablePointerDismissal={steady}>
      <Base.Portal>
        <Base.Backdrop className={styles.backdrop} />
        <Base.Popup
          data-dialog
          ref={popup}
          onKeyDown={onKeyDown}
          initialFocus={() => firstFocus(popup.current, danger)}
          finalFocus={returnTo}
          onFocus={settle}
          className={clsx(styles.popup, styles[size], tall && styles.tall)}
        >
          {onSubmit ? (
            <form className={styles.frame} onSubmit={submit}>
              {body}
            </form>
          ) : (
            <div className={styles.frame}>{body}</div>
          )}
        </Base.Popup>
      </Base.Portal>
    </Base.Root>
  );
}
