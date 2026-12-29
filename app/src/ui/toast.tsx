import { Toast } from '@base-ui/react/toast';
import clsx from 'clsx';
import { X } from 'lucide-react';
import { errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button, IconButton } from './Button';
import { NOTICE_ICONS, type NoticeKind } from './Notice';
import styles from './toast.module.css';

interface Extra {
  kind: NoticeKind;
  action?: { label: string; run: () => void } | undefined;
  /** How many times this notice has arrived. */
  count: number;
}

const manager = Toast.createToastManager<Extra>();

const acting = new Set<string>();

/** Notices on screen by content, so an identical one counts up instead of adding a box. */
const shown = new Map<string, { id: string; count: number; run: (() => void) | undefined }>();

interface Options {
  description?: string | undefined;
  kind?: NoticeKind;
  /** For example "Undo". */
  action?: Extra['action'];
  /** How many ms it stays. Missing, derived from the kind; callers with long sentences must allow more. */
  timeout?: number | undefined;
}

/**
 * A short message at the corner of the screen. Use a dialog for anything needing a decision. Returns a
 * function dismissing it.
 */
export function toast(
  title: string,
  { description, kind = 'info', action, timeout }: Options = {},
): () => void {
  const words = JSON.stringify([kind, title, description, action?.label]);
  const last = shown.get(words);
  // Same words with a button that does something else: merging would lose an action.
  const same = last && last.run === action?.run ? last : undefined;
  const count = (same?.count ?? 0) + 1;
  const id = manager.add({
    // Adding under the same ID replaces the old box and restarts its timer.
    ...(same && { id: same.id }),
    title,
    description,
    // With a button or an error it stays longer to be read.
    timeout: timeout ?? (kind === 'error' ? 12_000 : action ? 8_000 : 4_000),
    priority: kind === 'error' ? 'high' : 'low',
    data: { kind, action, count },
    onClose: () => {
      if (shown.get(words)?.id === id) shown.delete(words);
    },
  });
  shown.set(words, { id, count, run: action?.run });
  if (action) acting.add(id);
  return () => manager.close(id);
}

/** At most a line of title and two of description, even in the narrowest window. */
const isBrief = (title: unknown, description: unknown): boolean =>
  String(title).length <= 40 && String(description).length <= 75;

/** Closes messages with buttons once what is behind the button no longer applies. */
export function closeActions(): void {
  for (const id of acting) manager.close(id);
  acting.clear();
}

export function toastError(title: string, error: unknown): void {
  toast(title, { kind: 'error', description: errorMessage(error) });
}

export function ToastHost() {
  return (
    <Toast.Provider toastManager={manager} limit={4}>
      <Toast.Portal>
        <Toast.Viewport className={styles.viewport} aria-label={t('Notifications')}>
          <List />
        </Toast.Viewport>
      </Toast.Portal>
    </Toast.Provider>
  );
}

function List() {
  const { toasts, close } = Toast.useToastManager<Extra>();
  return toasts.map((toast) => {
    const { kind = 'info', action, count = 1 } = toast.data ?? {};
    const Icon = NOTICE_ICONS[kind];
    const button = action && (
      <Button
        size="sm"
        onClick={() => {
          close(toast.id);
          action.run();
        }}
      >
        {action.label}
      </Button>
    );
    const brief =
      toast.description && action && isBrief(toast.title, toast.description) && styles.brief;
    return (
      <Toast.Root key={toast.id} toast={toast} className={clsx(styles.toast, styles[kind], brief)}>
        <Icon size={16} aria-hidden className={styles.icon} />
        <div className={styles.words}>
          <div className={styles.head}>
            <Toast.Title className={styles.title} />
            {count > 1 && <span className={styles.count}>{`\u00d7${count}`}</span>}
          </div>
          <Toast.Description className={styles.description} />
          {toast.description && button && <div className={styles.below}>{button}</div>}
        </div>
        {!toast.description && button}
        <IconButton label={t('Close')} icon={X} size="sm" onClick={() => close(toast.id)} />
      </Toast.Root>
    );
  });
}
