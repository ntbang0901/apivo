import { formatNumber, t } from '@/i18n';
import { useSends } from '@/state/send';
import { Banner, EmptyState } from '@/ui/Notice';
import { BodySection as ResponseBody } from '../../response/body/BodySection';
import styles from './Answer.module.css';
import { Failed } from './Failed';

/** Một tin trả về, hay mảng các tin, đọc bằng khung body của response. */
export function GrpcBody({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  if (!report.response) return <Failed id={id} report={report} />;
  if (!report.response.size) return <EmptyState title={t('The server returned no message')} />;
  const dropped = report.grpc?.dropped;
  if (!dropped) return <ResponseBody id={id} />;
  return (
    <div className={styles.kept}>
      <Banner kind="warn">
        {t('Only the last messages are kept, the first {count} were dropped.', {
          count: formatNumber(dropped),
        })}
      </Banner>
      <ResponseBody id={id} />
    </div>
  );
}
