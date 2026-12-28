import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';

interface Props {
  message: string;
  isLoading?: boolean;
  onRetry?: (() => void) | undefined;
  /** Phần ruột đã bỏ nội dung này thì đọc lại cũng vô ích, chỉ còn cách gửi lại. */
  onResend?: (() => void) | undefined;
}

/** Không đọc được nội dung từ phần ruột. */
export function LoadFailed({ message, isLoading = false, onRetry, onResend }: Props) {
  const act = onResend ?? onRetry;
  return (
    <Banner
      kind={onRetry ? 'error' : 'warn'}
      actions={
        act && (
          <Button size="sm" busy={isLoading} onClick={act}>
            {onResend ? t('Gửi lại') : t('Thử lại')}
          </Button>
        )
      }
    >
      {message}
    </Banner>
  );
}
