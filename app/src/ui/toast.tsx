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
}

const manager = Toast.createToastManager<Extra>();

const acting = new Set<string>();

interface Options {
  description?: string | undefined;
  kind?: NoticeKind;
  /** Ví dụ "Hoàn tác". */
  action?: Extra['action'];
  /** Đứng bao nhiêu ms. Thiếu thì tính theo loại; câu dài thì nơi gọi phải cho thêm giờ. */
  timeout?: number | undefined;
}

/**
 * Báo ngắn ở góc màn hình. Việc gì cần người dùng quyết định thì dùng hộp thoại. Trả về hàm cất lời
 * báo đi.
 */
export function toast(
  title: string,
  { description, kind = 'info', action, timeout }: Options = {},
): () => void {
  const id = manager.add({
    title,
    description,
    // Có nút bấm hoặc có lỗi thì để lâu hơn cho kịp đọc.
    timeout: timeout ?? (kind === 'error' ? 12_000 : action ? 8_000 : 4_000),
    priority: kind === 'error' ? 'high' : 'low',
    data: { kind, action },
  });
  if (action) acting.add(id);
  return () => manager.close(id);
}

/** Đóng những thông báo có nút, khi việc sau nút đó không còn đúng chỗ. */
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
        <Toast.Viewport className={styles.viewport} aria-label={t('Thông báo')}>
          <List />
        </Toast.Viewport>
      </Toast.Portal>
    </Toast.Provider>
  );
}

function List() {
  const { toasts, close } = Toast.useToastManager<Extra>();
  return toasts.map((toast) => {
    const { kind = 'info', action } = toast.data ?? {};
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
    return (
      <Toast.Root key={toast.id} toast={toast} className={clsx(styles.toast, styles[kind])}>
        <Icon size={16} aria-hidden className={styles.icon} />
        <div className={styles.words}>
          <Toast.Title className={styles.title} />
          <Toast.Description className={styles.description} />
          {toast.description && button && <div className={styles.below}>{button}</div>}
        </div>
        {!toast.description && button}
        <IconButton label={t('Đóng')} icon={X} size="sm" onClick={() => close(toast.id)} />
      </Toast.Root>
    );
  });
}
