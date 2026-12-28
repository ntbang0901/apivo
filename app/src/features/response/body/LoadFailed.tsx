import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';

interface Props {
  message: string;
  isLoading?: boolean;
  onRetry: () => void;
}

/** Không đọc được nội dung từ phần ruột. Lỗi này thường qua đi, nên luôn có nút thử lại. */
export function LoadFailed({ message, isLoading = false, onRetry }: Props) {
  return (
    <Banner
      kind="error"
      actions={
        <Button size="sm" busy={isLoading} onClick={onRetry}>
          {t('Try again')}
        </Button>
      }
    >
      {message}
    </Banner>
  );
}
