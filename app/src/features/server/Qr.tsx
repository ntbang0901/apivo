import { t } from '@/i18n';
import styles from './server.module.css';

/** Room around the code that cameras need to find it. */
const QUIET = 4;

/** Draws the squares the engine worked out. Black on white in every theme, as cameras expect. */
export function Qr({ rows }: { rows: string[] }) {
  const size = rows.length + QUIET * 2;
  const path = rows
    .flatMap((row, y) =>
      [...row].flatMap((dark, x) => (dark === '1' ? [`M${x + QUIET} ${y + QUIET}h1v1h-1z`] : [])),
    )
    .join('');
  return (
    <svg
      className={styles.qr}
      viewBox={`0 0 ${size} ${size}`}
      role="img"
      aria-label={t('QR code for your authenticator app')}
      shapeRendering="crispEdges"
    >
      <rect width={size} height={size} fill="#fff" />
      <path d={path} fill="#000" />
    </svg>
  );
}
