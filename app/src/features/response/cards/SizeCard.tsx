import type { SendReport } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import styles from './cards.module.css';

/** Làm tròn xuống, vì "bớt được 100%" nghĩa là không còn gì. */
const savedPercent = (sent: number, full: number) => Math.floor((1 - sent / full) * 1000) / 10;

/** Dung lượng của lượt cuối, cả hai chiều. */
export function SizeCard({ report: { hops, response } }: { report: SendReport }) {
  const last = hops.at(-1);
  if (!response || !last) return null;
  const { headerBytes, bodyBytes, size, headers } = response;
  const rows = [
    { name: t('Headers'), sent: last.headerBytes, received: headerBytes },
    { name: t('Body trên đường truyền'), sent: last.bodyBytes, received: bodyBytes },
    {
      name: t('Cộng'),
      sent: last.headerBytes + last.bodyBytes,
      received: headerBytes + bodyBytes,
    },
  ];
  const packing = headers.find(({ name }) => /^content-encoding$/i.test(name))?.value;
  return (
    <>
      {hops.length > 1 && <strong>{t('Lượt cuối')}</strong>}
      <table className={styles.sizes}>
        <thead>
          <tr>
            <th>
              <span className="sr-only">{t('Phần')}</span>
            </th>
            <th>{t('Đã gửi')}</th>
            <th>{t('Đã nhận')}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ name, sent, received }) => (
            <tr key={name}>
              <th>{name}</th>
              <td>{formatBytes(sent)}</td>
              <td>{formatBytes(received)}</td>
            </tr>
          ))}
        </tbody>
      </table>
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
    </>
  );
}
