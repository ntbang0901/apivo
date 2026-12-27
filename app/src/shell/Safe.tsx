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
      title={t('Phần này gặp lỗi')}
      actions={
        <>
          <Button variant="primary" onClick={retry}>
            {t('Thử lại')}
          </Button>
          <Button onClick={() => void reloadWindow()}>{t('Tải lại cửa sổ')}</Button>
          <Button onClick={showLog}>{t('Hiện nhật ký')}</Button>
        </>
      }
    >
      {t('Những phần khác vẫn dùng được, và chữ chưa lưu vẫn còn trong bản nháp.')}
    </EmptyState>
  );
}

export function tellBrokenDialog(error: unknown): void {
  report('dialog', error);
  toast(t('Hộp thoại vừa gặp lỗi'), {
    kind: 'error',
    description: t('Nó đã được đóng lại. Chi tiết nằm trong nhật ký của app.'),
    action: { label: t('Hiện nhật ký'), run: showLog },
  });
}
