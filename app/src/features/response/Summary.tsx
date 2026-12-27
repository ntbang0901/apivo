import { Ellipsis, Globe, GlobeLock, TriangleAlert } from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';
import type { SendReport } from '@/engine/api';
import { httpTone, StatusPill } from '@/features/parts/responseHeader/StatusPill';
import { t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { contributions, responseMenu } from '@/shell/registry';
import { useSends } from '@/state/send';
import { IconButton } from '@/ui/Button';
import { HoverCard } from '@/ui/HoverCard';
import { Badge } from '@/ui/Labels';
import { Menu } from '@/ui/Menu';
import { NetworkCard } from './cards/NetworkCard';
import { SizeCard } from './cards/SizeCard';
import { StatusCard } from './cards/StatusCard';
import { TimeCard } from './cards/TimeCard';
import { certificateProblem } from './certificate';
import { receivedBytes } from './received';
import styles from './Summary.module.css';

interface Props {
  id: string;
  onNetwork: () => void;
  /** Công cụ đứng giữa phần tóm tắt và nút "…". */
  children?: ReactNode;
}

/** Trạng thái, thời gian, dung lượng và đường truyền, luôn thấy dù đang xem mục nào. */
export function Summary({ id, onNetwork, children }: Props) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  const { response, state } = report;
  if (!response) {
    return (
      <>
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
        {children}
        <More id={id} report={report} />
      </>
    );
  }
  const { status, reason } = response;
  // Ví dụ hiện ra để xem trước thì chưa đi qua mạng, không có thời gian hay kết nối nào để nói.
  const wasSent = report.hops.length > 0;
  const isOdd = certificateProblem(report.hops.at(-1)?.connection);
  return (
    <>
      <HoverCard
        label={t('Mã trạng thái')}
        content={(close) => <StatusCard id={id} report={report} onLeave={close} />}
      >
        <StatusPill tone={httpTone(status)}>
          {/* 0 là response mẫu mà đặc tả không ghi mã. */}
          {status || '–'}
          {reason && <span data-shed="4"> {reason}</span>}
        </StatusPill>
      </HoverCard>
      {wasSent && (
        <span className={styles.item} data-shed="6">
          <HoverCard label={t('Thời gian')} content={<TimeCard report={report} />}>
            <button
              type="button"
              className={styles.number}
              aria-label={`${t('Thời gian')}: ${formatMs(report.elapsed)}`}
            >
              {formatMs(report.elapsed)}
            </button>
          </HoverCard>
        </span>
      )}
      <span className={styles.item} data-shed="5">
        <HoverCard label={t('Dung lượng')} content={<SizeCard report={report} />}>
          <button
            type="button"
            className={styles.number}
            aria-label={`${t('Dung lượng')}: ${formatBytes(receivedBytes(report))}`}
          >
            {formatBytes(receivedBytes(report))}
          </button>
        </HoverCard>
      </span>
      {wasSent && (
        // Chứng chỉ có vấn đề thì không bao giờ bớt, vì người dùng sẽ không tự mở ra xem.
        <span className={styles.item} data-shed={isOdd ? undefined : 9}>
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
        </span>
      )}
      <span className={styles.divider} />
      {children}
      <More id={id} report={report} />
    </>
  );
}

/** Biểu tượng đổi khi chứng chỉ có vấn đề, vì người dùng sẽ không tự mở ra xem. */
function NetworkButton({ report, ...rest }: { report: SendReport } & ComponentProps<'button'>) {
  const connection = report.hops.at(-1)?.connection;
  const isOdd = certificateProblem(connection);
  const Icon = isOdd ? TriangleAlert : connection?.tls ? GlobeLock : Globe;
  return (
    <button
      type="button"
      aria-label={isOdd ? t('Kết nối, chứng chỉ có vấn đề') : t('Kết nối')}
      className={isOdd ? styles.odd : styles.number}
      {...rest}
    >
      <Icon size={15} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
    </button>
  );
}

function More({ id, report }: { id: string; report: SendReport }) {
  if (!contributions('responseMenus').length) return null;
  return (
    <Menu align="end" items={() => responseMenu(id, report)}>
      <IconButton label={t('Việc khác với response')} icon={Ellipsis} size="sm" />
    </Menu>
  );
}
