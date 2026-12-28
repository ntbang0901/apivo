import type { SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { LongText } from '@/ui/LongText';
import { Banner } from '@/ui/Notice';

/**
 * Vì sao lần gửi không có kết quả, dùng khi đang mở một mục khác mục nói chuyện đó: không có nó thì
 * không ai biết vì sao mục đang xem lại trống.
 */
export function NoAnswerBanner({ report, onFix }: { report: SendReport; onFix: () => void }) {
  if (report.response || !report.error) return null;
  return (
    <Banner
      kind="error"
      actions={
        <Button size="sm" onClick={onFix}>
          {t('See how to fix it')}
        </Button>
      }
    >
      <LongText text={sentence(report.error.message)} limit={240} />
    </Banner>
  );
}
