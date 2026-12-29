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
  /** Tools sit between the summary and the "…" button. */
  children?: ReactNode;
}

/** Status, time, size and network, always visible whatever section is viewed. */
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
              failed: t('No response'),
              notSent: t('Not sent'),
              skipped: t('Skipped'),
              cancelled: t('Canceled'),
            }[state]
          }
        </Badge>
        {children}
        <More id={id} report={report} />
      </>
    );
  }
  const { status, reason } = response;
  // An example shown as a preview never crossed the network, so there is no time or connection to tell.
  const wasSent = report.hops.length > 0;
  const isOdd = certificateProblem(report.hops.at(-1)?.connection);
  return (
    <>
      <HoverCard
        label={t('Status code')}
        content={(close) => <StatusCard id={id} report={report} onLeave={close} />}
      >
        <StatusPill tone={httpTone(status)}>
          {/* 0 is a sample response whose spec gives no code. */}
          {status || '–'}
          {reason && <span data-shed="4"> {reason}</span>}
        </StatusPill>
      </HoverCard>
      {wasSent && (
        <span className={styles.item} data-shed="6">
          <HoverCard label={t('Time')} content={<TimeCard report={report} />}>
            <button
              type="button"
              className={styles.number}
              aria-label={`${t('Time')}: ${formatMs(report.elapsed)}`}
            >
              {formatMs(report.elapsed)}
            </button>
          </HoverCard>
        </span>
      )}
      <span className={styles.item} data-shed="5">
        <HoverCard label={t('Size')} content={<SizeCard report={report} />}>
          <button
            type="button"
            className={styles.number}
            aria-label={`${t('Size')}: ${formatBytes(receivedBytes(report))}`}
          >
            {formatBytes(receivedBytes(report))}
          </button>
        </HoverCard>
      </span>
      {wasSent && (
        // A certificate problem is never dropped, since users will not open it on their own.
        <span className={styles.item} data-shed={isOdd ? undefined : 9}>
          <HoverCard
            label={t('Connection')}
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

/** The icon changes on a certificate problem, since users will not open it on their own. */
function NetworkButton({ report, ...rest }: { report: SendReport } & ComponentProps<'button'>) {
  const connection = report.hops.at(-1)?.connection;
  const isOdd = certificateProblem(connection);
  const Icon = isOdd ? TriangleAlert : connection?.tls ? GlobeLock : Globe;
  return (
    <button
      type="button"
      aria-label={isOdd ? t('Connection, certificate problem') : t('Connection')}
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
      <IconButton label={t('More actions for the response')} icon={Ellipsis} size="sm" />
    </Menu>
  );
}
