import type { SendReport } from '@/engine/api';
import { Connection } from '@/features/parts/Connection';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';

export function NetworkCard({ report, onMore }: { report: SendReport; onMore: () => void }) {
  const last = report.hops.at(-1);
  if (!last?.connection) return <p>{t('Chưa nối được tới server.')}</p>;
  return (
    <>
      <Connection brief connection={last.connection} version={last.version} />
      <div>
        <Button size="sm" onClick={onMore}>
          {t('Xem mục Mạng')}
        </Button>
      </div>
    </>
  );
}
