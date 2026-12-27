import { Globe, MoreHorizontal, TriangleAlert } from 'lucide-react';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { contributions, responseMenu } from '@/shell/registry';
import { useSends } from '@/state/send';
import { IconButton } from '@/ui/Button';
import { HoverCard } from '@/ui/HoverCard';
import { Badge, StatusBadge } from '@/ui/Labels';
import { Menu } from '@/ui/Menu';
import { NetworkCard } from './cards/NetworkCard';
import { SizeCard } from './cards/SizeCard';
import { StatusCard } from './cards/StatusCard';
import { TimeCard } from './cards/TimeCard';
import styles from './Summary.module.css';

interface Props {
  id: string;
  onNetwork: () => void;
}

/** Trạng thái, thời gian, dung lượng và đường truyền, luôn thấy dù đang xem mục nào. */
export function Summary({ id, onNetwork }: Props) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  const { response, state } = report;
  if (!response) {
    return (
      <Badge tone={state === 'failed' || state === 'notSent' ? 'error' : 'plain'}>
        {
          {
            answered: '',
            failed: t('Không có response'),
            notSent: t('Chưa gửi'),
            skipped: t('Đã bỏ qua'),
            cancelled: t('Đã hủy'),
          }[state]
        }
      </Badge>
    );
  }
  const { status, reason, size } = response;
  // Ví dụ hiện ra để xem trước thì chưa đi qua mạng, không có thời gian hay kết nối nào để nói.
  const wasSent = report.hops.length > 0;
  return (
    <div className={styles.summary}>
      <HoverCard
        label={t('Mã trạng thái')}
        content={(close) => <StatusCard id={id} report={report} onLeave={close} />}
      >
        <button type="button" className={styles.status}>
          <StatusBadge status={status} reason={reason} />
        </button>
      </HoverCard>
      {wasSent && (
        <HoverCard label={t('Thời gian')} content={<TimeCard report={report} />}>
          <button type="button" className={styles.number}>
            {formatMs(report.elapsed)}
          </button>
        </HoverCard>
      )}
      <HoverCard label={t('Dung lượng')} content={<SizeCard report={report} />}>
        <button type="button" className={styles.number}>
          {formatBytes(size)}
        </button>
      </HoverCard>
      {wasSent && (
        <HoverCard
          label={t('Kết nối')}
          content={(close) => (
            <NetworkCard
              report={report}
              onMore={() => {
                close();
                onNetwork();
              }}
            />
          )}
        >
          <NetworkButton report={report} />
        </HoverCard>
      )}
      <More id={id} report={report} />
    </div>
  );
}

/** Biểu tượng đổi khi chứng chỉ có vấn đề, vì người dùng sẽ không tự mở ra xem. */
function NetworkButton({ report, ...rest }: { report: SendReport }) {
  const tls = report.hops.at(-1)?.connection?.tls;
  const isOdd = Boolean(
    tls?.verifyError ||
      tls?.certificates[0]?.problems.length ||
      tls?.client?.certificate?.problems.length,
  );
  const Icon = isOdd ? TriangleAlert : Globe;
  return (
    <button
      type="button"
      aria-label={isOdd ? t('Kết nối, chứng chỉ có vấn đề') : t('Kết nối')}
      className={isOdd ? styles.odd : styles.number}
      {...rest}
    >
      <Icon size={14} aria-hidden />
    </button>
  );
}

function More({ id, report }: { id: string; report: SendReport }) {
  if (!contributions('responseMenus').length) return null;
  return (
    <Menu align="end" items={() => responseMenu(id, report)}>
      <IconButton label={t('Việc khác với response')} icon={MoreHorizontal} size="sm" />
    </Menu>
  );
}
