import type { GrpcResult } from '@/engine/api';
import { StatusPill } from '@/features/parts/responseHeader/StatusPill';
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
  const store = useSends((state) => state.sending[id]?.stores?.[0]);
  if (isRunning) {
    return (
      <Badge>{store ? t('Đang lấy giá trị từ kho “{store}”…', { store }) : t('Đang gọi')}</Badge>
    );
  }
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
    <>
      <Code result={result} />
      <span className={styles.number} data-shed="6">
        {formatMs(report.elapsed)}
      </span>
      {result.kind !== 'unary' && (
        <span className={styles.number} data-shed="2">
          {t('gửi {sent}, nhận {received} tin', {
            sent: formatNumber(result.sent),
            received: formatNumber(result.received),
          })}
        </span>
      )}
      <span className={styles.number} title={t('Dung lượng nhận')} data-shed="5">
        {formatBytes(result.receivedBytes)}
      </span>
    </>
  );
}

function Code({ result }: { result: GrpcResult }) {
  return (
    <Popover
      title={`${result.code} ${result.name}`}
      trigger={
        <StatusPill tone={result.code === 0 ? 'ok' : 'error'} aria-label={t('Mã trạng thái')}>
          {result.code}
          <span data-shed="4"> {result.name}</span>
        </StatusPill>
      }
    >
      <p className={styles.explain}>{sentence(result.explain)}</p>
      {result.message && <p className={styles.explain}>{result.message}</p>}
    </Popover>
  );
}
