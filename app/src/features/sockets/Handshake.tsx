import { allowHost } from '@/features/parts/allowHost';
import { secondOf } from '@/features/parts/days';
import { BodyBlock, HopRow } from '@/features/parts/HopDetails';
import { StaleNotice } from '@/features/parts/StaleNotice';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Badge, StatusBadge } from '@/ui/Labels';
import { LongText } from '@/ui/LongText';
import { Banner } from '@/ui/Notice';
import { BusyLine } from '@/ui/Spinner';
import { fixesFor } from './fixes';
import styles from './Handshake.module.css';
import { connect } from './live';
import type { Live } from './store';

/** Server đã trả lời gì khi được xin mở kết nối. */
export function Handshake({ id, live }: { id: string; live: Live }) {
  const { report, heartbeat } = live.view;
  if (!report)
    return <BusyLine className={styles.waiting}>{t('Đang chờ server trả lời…')}</BusyLine>;
  const { response, error, hops, warnings, missingVariables, barred } = report;
  const skipped = report.state === 'skipped';
  // Bị từ chối thì lời server gửi kèm là thứ cần đọc trước, nên không để nó nằm cuối trang.
  const refused = response && response.status !== 101 ? hops.at(-1)?.response : null;
  return (
    <div className={styles.page}>
      {response && (
        <div>
          <StatusBadge status={response.status} reason={response.reason} />
        </div>
      )}
      {skipped && <Banner kind="warn">{t('Script đã bỏ qua nên app không nối')}</Banner>}
      {report.state === 'cancelled' && <Banner>{t('Đã thôi nối trước khi server trả lời')}</Banner>}
      {error && (
        <Banner
          kind="error"
          actions={fixesFor(id, report).map(({ label, run }) => (
            <Button key={label} size="sm" onClick={run}>
              {label}
            </Button>
          ))}
        >
          {/* Mã đã có nhãn riêng. */}
          <LongText text={sentence(error.message.replace(` (${error.code})`, ''))} limit={300} />
          {error.hint && <div className={styles.hint}>{sentence(error.hint)}</div>}
          {error.code && !response && <Badge>{error.code}</Badge>}
        </Banner>
      )}
      <StaleNotice id={id} report={report} />
      {refused && <BodyBlock title={t('Body nhận được')} body={refused.body} />}
      {barred.map((one) => (
        <Banner
          key={`${one.name} ${one.host}`}
          kind="warn"
          actions={
            <Button
              size="sm"
              onClick={async () => {
                if (await allowHost(one)) await connect(id);
              }}
            >
              {t('Cho phép máy này rồi nối lại')}
            </Button>
          }
        >
          {t('Giá trị {name} trong két không được phép tới {host}', {
            name: one.name,
            host: one.host,
          })}
        </Banner>
      ))}
      {warnings.map((text) => (
        <Banner key={text} kind="warn">
          {sentence(text)}
        </Banner>
      ))}
      {missingVariables.length > 0 && (
        <Banner kind="warn">
          {t('Biến chưa có giá trị: {names}', { names: missingVariables.join(', ') })}
        </Banner>
      )}
      {heartbeat.last !== null && (
        <p className={styles.note}>
          {t('Server đã ping {count} lần, lần cuối lúc {time}', {
            count: heartbeat.pings,
            time: secondOf(heartbeat.last, true),
          })}
        </p>
      )}
      {hops.map((hop, index) => (
        <HopRow
          key={index}
          hop={hop}
          open={index === hops.length - 1}
          withReceivedBody={!refused || index < hops.length - 1}
        />
      ))}
    </div>
  );
}
