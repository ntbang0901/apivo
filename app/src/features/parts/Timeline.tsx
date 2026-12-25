import type { TimingsView } from '@/engine/api';
import { t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import styles from './Timeline.module.css';

/** Mỗi chặng một dòng, thanh bắt đầu ở lúc chặng trước kết thúc. */
export function Timeline({ timings }: { timings: TimingsView }) {
  const { dns, tcp, tls, send, wait, download, total } = timings;
  const phases = [
    { name: t('Tìm địa chỉ (DNS)'), length: dns },
    { name: t('Nối tới server (TCP)'), length: tcp },
    { name: t('Bắt tay TLS'), length: tls },
    { name: t('Gửi request'), length: send },
    { name: t('Chờ server xử lý'), length: wait },
    { name: t('Nhận response'), length: download },
  ];
  let at = 0;
  const share = (ms: number) => `${total ? (ms / total) * 100 : 0}%`;
  return (
    <div className={styles.timeline}>
      {phases.map(({ name, length }) => {
        if (length === null) return null;
        const left = at;
        at += length;
        return (
          <div key={name} className={styles.row}>
            <span className={styles.name}>{name}</span>
            <span className={styles.track} aria-hidden>
              <span className={styles.bar} style={{ left: share(left), width: share(length) }} />
            </span>
            <span className={styles.length}>{formatMs(length)}</span>
          </div>
        );
      })}
      <div className={styles.total}>
        <span className={styles.name}>{t('Tổng cộng')}</span>
        <span />
        <span className={styles.length}>{formatMs(total)}</span>
      </div>
    </div>
  );
}
