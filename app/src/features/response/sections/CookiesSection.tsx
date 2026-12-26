import { Cookie } from 'lucide-react';
import { formatDate, t } from '@/i18n';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { domainOf, openCookies } from '../../parts/cookies';
import { cookiesFrom } from '../cookies';
import styles from './sections.module.css';

const NONE = 0;
export const useCookieCount = (id: string) =>
  useSends((state) => {
    const report = state.reports[id];
    return report ? cookiesFrom(report.hops).length : NONE;
  });

export function CookiesSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const cookies = report ? cookiesFrom(report.hops) : [];
  const jar = <JarButton url={report?.hops.at(-1)?.url} />;
  if (!cookies.length) {
    return (
      <EmptyState icon={Cookie} title={t('Response này không đặt cookie nào')} actions={jar} />
    );
  }
  const yes = (on: boolean) => (on ? t('Có') : '');
  const expiry = (at: number | null) => {
    if (at === null) return t('Khi đóng phiên');
    if (at <= Date.now()) return t('Đã hết hạn');
    return formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });
  };
  return (
    <div className={styles.page}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th>{t('Tên')}</th>
            <th>{t('Giá trị')}</th>
            <th>Domain</th>
            <th>Path</th>
            <th>{t('Hết hạn')}</th>
            <th>HttpOnly</th>
            <th>Secure</th>
            <th>SameSite</th>
          </tr>
        </thead>
        <tbody className="selectable">
          {cookies.map((cookie) => (
            <tr key={`${cookie.name} ${cookie.domain} ${cookie.path}`}>
              <td className="mono">
                {cookie.name}
                {cookie.refused && (
                  <div className={styles.refused}>
                    {t('Không được nhận: {why}', { why: cookie.refused })}
                  </div>
                )}
              </td>
              <td className="mono">{cookie.value}</td>
              <td>{cookie.domain}</td>
              <td>{cookie.path}</td>
              <td>{expiry(cookie.expiresAt)}</td>
              <td>{yes(cookie.httpOnly)}</td>
              <td>{yes(cookie.secure)}</td>
              <td>{cookie.sameSite}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div>{jar}</div>
    </div>
  );
}

function JarButton({ url = '' }: { url?: string | undefined }) {
  const host = domainOf(url);
  if (!host) return null;
  return (
    <Button size="sm" icon={Cookie} onClick={() => openCookies(host)}>
      {t('Mở kho cookie của {host}', { host })}
    </Button>
  );
}
