import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { openQuestions } from './QuestionDialog';
import { useSync } from './state';

/** Dải báo ở đầu khung soạn khi mục đang mở có chỗ hai máy cùng sửa. Vẫn gửi được. */
export function QuestionNotice({ id }: { id: string }) {
  const isAsked = useSync(({ state }) => state?.asking.includes(id) ?? false);
  if (!isAsked) return null;
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={() => void openQuestions(id)}>
          {t('Xem và chọn')}
        </Button>
      }
    >
      {t('Hai máy cùng sửa một chỗ ở đây. File đang giữ một bản, bản kia chờ bạn chọn.')}
    </Banner>
  );
}
