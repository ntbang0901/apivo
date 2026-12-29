import type { SendReport } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { receivedBytes } from '../received';
import { CopyValue } from './CopyValue';
import styles from './cards.module.css';

/** Rounded down, since "saved 100%" would mean nothing left. */
const savedPercent = (sent: number, full: number) => Math.floor((1 - sent / full) * 1000) / 10;

/** The sizes of the last round trip, both ways. */
export function SizeCard({ report }: { report: SendReport }) {
  const { hops, response } = report;
  if (!response) return null;
  const last = hops.at(-1);
  const { headerBytes, bodyBytes, size, headers } = response;
  // An example never sent only has the size of the body itself.
  const rows = last
    ? [
        { name: 'Headers', received: headerBytes, sent: last.headerBytes },
        { name: 'Body', received: bodyBytes, sent: last.bodyBytes },
        {
          name: t('Total'),
          received: headerBytes + bodyBytes,
          sent: last.headerBytes + last.bodyBytes,
        },
      ]
    : [];
  const packing = headers.find(({ name }) => /^content-encoding$/i.test(name))?.value;
  return (
    <div className={styles.card}>
      <div className={styles.head}>
        <strong>{t('Size')}</strong>
        <CopyValue className={styles.total}>{formatBytes(receivedBytes(report))}</CopyValue>
      </div>
      {hops.length > 1 && <p>{t('Last round trip')}</p>}
      {rows.length > 0 && (
        <table className={styles.sizes}>
          <thead>
            <tr>
              <th>
                <span className="sr-only">{t('Part')}</span>
              </th>
              <th>{t('Received')}</th>
              <th>{t('Sent')}</th>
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
          {t('The body was compressed with {packing} and unpacks to {size}.', {
            packing,
            size: formatBytes(size),
          })}{' '}
          {bodyBytes < size
            ? t('Compression saved {percent}%.', {
                percent: formatNumber(savedPercent(bodyBytes, size), 1),
              })
            : t("Compression didn't make this body smaller.")}
        </p>
      )}
    </div>
  );
}
