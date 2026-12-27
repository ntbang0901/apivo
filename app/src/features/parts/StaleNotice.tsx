import { useState } from 'react';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { sendAgain } from './sendAgain';

/** Server từ chối một giá trị đã giữ từ lâu: rất có thể mật khẩu vừa đổi trong kho. */
export function StaleNotice({ id, report }: { id: string; report: SendReport }) {
  const [used, setUsed] = useState<string | null>(null);
  const { stale } = report;
  if (!stale.length || used === report.id) return null;
  const again = () => {
    setUsed(report.id);
    void sendAgain(id);
  };
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={again}>
          {t('Lấy giá trị mới rồi gửi lại')}
        </Button>
      }
    >
      {stale
        .map(({ name, age }) =>
          t('“{name}” lấy từ kho cách đây {count} phút', {
            name,
            count: Math.max(1, Math.round(age / 60_000)),
          }),
        )
        .join('. ')}
      {'. '}
      {t('Có thể giá trị trong kho đã đổi.')}
    </Banner>
  );
}
