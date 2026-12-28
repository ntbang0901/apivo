import { CircleAlert } from 'lucide-react';
import { type ReactNode, useEffect } from 'react';
import { t } from '@/i18n';
import { reloadWindow } from '@/state/leaving';
import { report, showLog } from '@/state/mishaps';
import { Button } from '@/ui/Button';
import { Guard } from '@/ui/Guard';
import { EmptyState } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { dismissBoot } from './Starting';

interface SafeProps {
  /** Tên phần này trong nhật ký, ví dụ `tab:item`. */
  place: string;
  /** Thứ đang được mở ở đây. Đổi sang thứ khác thì vẽ lại từ đầu. */
  of?: string;
  /** Phần nhỏ như một nút ở thanh trạng thái, hỏng thì chỉ biến mất. */
  small?: boolean;
  children: ReactNode;
}

/** Một phần của cửa sổ. Nó hỏng thì chỉ chỗ này hiện lời báo, những phần khác vẫn dùng được. */
export function Safe({ place, of = '', small = false, children }: SafeProps) {
  return (
    <Guard
      resetKey={`${place} ${of}`}
      onError={(error) => report(place, error)}
      fallback={(retry) => !small && <Broken retry={retry} />}
    >
      {children}
    </Guard>
  );
}

function Broken({ retry }: { retry: () => void }) {
  // Hỏng ngay từ lần vẽ đầu thì `App` không kịp gỡ màn khởi động, và nó che luôn lời báo này.
  useEffect(dismissBoot, []);
  return (
    <EmptyState
      icon={CircleAlert}
      title={t('This part ran into an error')}
      actions={
        <>
          <Button variant="primary" onClick={retry}>
            {t('Try again')}
          </Button>
          <Button onClick={() => void reloadWindow()}>{t('Reload window')}</Button>
          <Button onClick={showLog}>{t('Show log')}</Button>
        </>
      }
    >
      {t('Everything else still works, and unsaved text is kept as a draft.')}
    </EmptyState>
  );
}

export function tellBrokenDialog(error: unknown): void {
  report('dialog', error);
  toast(t('The dialog ran into an error'), {
    kind: 'error',
    description: t('It was closed. Details are in the app log.'),
    action: { label: t('Show log'), run: showLog },
  });
}
