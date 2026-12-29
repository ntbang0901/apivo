import type { SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { LongText } from '@/ui/LongText';
import { Banner } from '@/ui/Notice';

/**
 * Why a send has no result, used while viewing a section other than the one that says so: without it nobody
 * knows why that section is empty.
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
