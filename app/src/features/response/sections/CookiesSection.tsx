import clsx from 'clsx';
import { Cookie, Copy, ListChecks } from 'lucide-react';
import { addChecks, cookieCheck } from '@/features/parts/checks';
import { formatDate, fromEngine, t } from '@/i18n';
import { useHeldScroll } from '@/state/held';
import { useSends } from '@/state/send';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { LongText } from '@/ui/LongText';
import { ContextMenu } from '@/ui/Menu';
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
  const scroll = useHeldScroll(`cookies ${id}`);
  const cookies = report ? cookiesFrom(report.hops) : [];
  const jar = <JarButton url={report?.hops.at(-1)?.url} />;
  if (!cookies.length) {
    return (
      <EmptyState icon={Cookie} title={t("This response doesn't set any cookies")} actions={jar} />
    );
  }
  const yes = (on: boolean) => (on ? t('Yes') : '');
  const expiry = (at: number | null) => {
    if (at === null) return t('End of session');
    if (at <= Date.now()) return t('Expired');
    return formatDate(at, { dateStyle: 'medium', timeStyle: 'short' });
  };
  return (
    <div ref={scroll} className={styles.page}>
      <div className={styles.frame}>
        <table className={styles.table}>
          <thead>
            <tr>
              <th>{t('Name')}</th>
              <th>{t('Value')}</th>
              <th>Domain</th>
              <th>Path</th>
              <th>{t('Expires')}</th>
              <th>HttpOnly</th>
              <th>Secure</th>
              <th>SameSite</th>
            </tr>
          </thead>
          <ContextMenu
            items={(target) => {
              const name = target.closest<HTMLElement>('[data-cookie]')?.dataset.cookie;
              return name ? [checkCookie(id, name)] : [];
            }}
          >
            <tbody className="selectable">
              {cookies.map((cookie, index) => (
                <tr key={index} data-cookie={cookie.name}>
                  <td className="mono">
                    <div className={styles.long}>
                      <LongText text={cookie.name} />
                      {cookie.refused && (
                        <div className={styles.refused}>
                          {cookie.isUnsure
                            ? t('A cookie with this name was rejected: {why}', {
                                why: fromEngine(cookie.refused),
                              })
                            : t('Rejected: {why}', { why: fromEngine(cookie.refused) })}
                        </div>
                      )}
                    </div>
                  </td>
                  <td className="mono">
                    <div className={clsx(styles.long, styles.cookie)}>
                      <span>
                        <LongText text={cookie.value} />
                      </span>
                      {cookie.value && (
                        <IconButton
                          label={t('Copy value')}
                          icon={Copy}
                          size="sm"
                          onClick={() => void copyText(cookie.value)}
                        />
                      )}
                    </div>
                  </td>
                  <td>{cookie.domain}</td>
                  <td>
                    <LongText text={cookie.path} limit={60} />
                  </td>
                  <td>{expiry(cookie.expiresAt)}</td>
                  <td>{yes(cookie.httpOnly)}</td>
                  <td>{yes(cookie.secure)}</td>
                  <td>{cookie.sameSite}</td>
                </tr>
              ))}
            </tbody>
          </ContextMenu>
        </table>
      </div>
      <div>{jar}</div>
    </div>
  );
}

const checkCookie = (id: string, name: string) => ({
  label: t('Check this cookie is always set'),
  icon: ListChecks,
  onSelect: () => void addChecks(id, [cookieCheck(name)]),
});

function JarButton({ url = '' }: { url?: string | undefined }) {
  const host = domainOf(url);
  if (!host) return null;
  return (
    <Button size="sm" icon={Cookie} onClick={() => openCookies(host)}>
      {t('Open the cookie jar for {host}', { host })}
    </Button>
  );
}
