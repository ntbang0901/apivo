import { useState } from 'react';
import { t } from '@/i18n';
import { sendRequest, useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { toastError } from '@/ui/toast';

/** Server từ chối một giá trị đã giữ từ lâu: rất có thể mật khẩu vừa đổi trong kho. */
export function StaleNotice({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const [used, setUsed] = useState<string | null>(null);
  const stale = report?.stale ?? [];
  if (!report || !stale.length || used === report.id) return null;
  const again = async () => {
    setUsed(report.id);
    try {
      await sendRequest(id);
    } catch (error) {
      toastError(t('Chưa gửi được'), error);
    }
  };
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={() => void again()}>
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
