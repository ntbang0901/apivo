import type { GrpcResult } from '@/engine/api';
import { formatNumber, sentence, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { useSends } from '@/state/send';
import { Badge } from '@/ui/Labels';
import { Popover } from '@/ui/Popover';
import { useCalls } from '../calls';
import styles from './Answer.module.css';

/** Mã trạng thái, thời gian, số tin và dung lượng. */
export function Status({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const isRunning = useCalls((state) => id in state.running);
  if (isRunning) return <Badge>{t('Đang gọi')}</Badge>;
  if (!report) return null;
  const result = report.response ? report.grpc : null;
  if (!result) {
    const tone = report.state === 'cancelled' || report.state === 'skipped' ? 'plain' : 'error';
    return (
      <Badge tone={tone}>
        {report.state === 'notSent' ? t('Chưa gọi') : t('Không có kết quả')}
      </Badge>
    );
  }
  return (
    <div className={styles.status}>
      <Code result={result} />
      <span>{formatMs(report.elapsed)}</span>
      {result.kind !== 'unary' && (
        <span>
          {t('gửi {sent}, nhận {received} tin', {
            sent: formatNumber(result.sent),
            received: formatNumber(result.received),
          })}
        </span>
      )}
      <span title={t('Dung lượng nhận')}>{formatBytes(result.receivedBytes)}</span>
    </div>
  );
}

function Code({ result }: { result: GrpcResult }) {
  return (
    <Popover
      title={`${result.code} ${result.name}`}
      trigger={
        <button type="button" className={styles.code} aria-label={t('Mã trạng thái')}>
          <Badge tone={result.code === 0 ? 'ok' : 'error'}>
            {result.code} {result.name}
          </Badge>
        </button>
      }
    >
      <p className={styles.explain}>{sentence(result.explain)}</p>
      {result.message && <p className={styles.explain}>{result.message}</p>}
    </Popover>
  );
}
