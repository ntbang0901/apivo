import type { SendReport } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { receivedBytes } from '../received';
import { CopyValue } from './CopyValue';
import styles from './cards.module.css';

/** Làm tròn xuống, vì "bớt được 100%" nghĩa là không còn gì. */
const savedPercent = (sent: number, full: number) => Math.floor((1 - sent / full) * 1000) / 10;

/** Dung lượng của lượt cuối, cả hai chiều. */
export function SizeCard({ report }: { report: SendReport }) {
  const { hops, response } = report;
  if (!response) return null;
  const last = hops.at(-1);
  const { headerBytes, bodyBytes, size, headers } = response;
  // Ví dụ chưa đi qua mạng thì chỉ có cỡ của chính body.
  const rows = last
    ? [
        { name: 'Headers', received: headerBytes, sent: last.headerBytes },
        { name: 'Body', received: bodyBytes, sent: last.bodyBytes },
        {
          name: t('Tổng cộng'),
          received: headerBytes + bodyBytes,
          sent: last.headerBytes + last.bodyBytes,
        },
      ]
    : [];
  const packing = headers.find(({ name }) => /^content-encoding$/i.test(name))?.value;
  return (
    <div className={styles.card}>
      <div className={styles.head}>
        <strong>{t('Dung lượng')}</strong>
        <CopyValue className={styles.total}>{formatBytes(receivedBytes(report))}</CopyValue>
      </div>
      {hops.length > 1 && <p>{t('Lượt cuối')}</p>}
      {rows.length > 0 && (
        <table className={styles.sizes}>
          <thead>
            <tr>
              <th>
                <span className="sr-only">{t('Phần')}</span>
              </th>
              <th>{t('Đã nhận')}</th>
              <th>{t('Đã gửi')}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(({ name, received, sent }) => (
              <tr key={name}>
                <th>{name}</th>
                <td>
                  <CopyValue>{formatBytes(received)}</CopyValue>
                </td>
                <td>
                  <CopyValue>{formatBytes(sent)}</CopyValue>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {packing && bodyBytes > 0 && (
        <p className={styles.advice}>
          {t('Body nén bằng {packing}, giải nén ra {size}.', { packing, size: formatBytes(size) })}{' '}
          {bodyBytes < size
            ? t('Nén bớt được {percent}%.', {
                percent: formatNumber(savedPercent(bodyBytes, size), 1),
              })
            : t('Nén ở đây không làm body nhỏ đi.')}
        </p>
      )}
    </div>
  );
}
