import { Lock, LockOpen, Repeat, TriangleAlert } from 'lucide-react';
import type { CertificateProblem, CertificateView, ConnectionView } from '@/engine/api';
import { formatDate, formatNumber, t } from '@/i18n';
import styles from './Connection.module.css';

interface Props {
  connection: ConnectionView;
  /** The HTTP version used. */
  version: string;
}

/** Connected from where to where, with what. */
export function Connection({ connection, version }: Props) {
  const { local, remote, reused, proxy, tls, mock } = connection;
  const client = tls?.client;
  const own = client?.certificate;
  const Icon = tls?.verifyError ? LockOpen : Lock;
  return (
    <>
      <dl className={`${styles.facts} selectable`}>
        {mock && (
          <>
            <dt>{t('Answered by')}</dt>
            <dd>{t('the “{name}” mock on this machine, not the real server', { name: mock })}</dd>
          </>
        )}
        <dt>{proxy ? t('Proxy URL') : t('Server URL')}</dt>
        <dd>
          {remote ?? t('Unknown')}
          {reused && (
            <span className={styles.tag}>
              <Repeat size={11} aria-hidden /> {t('reused an existing connection')}
            </span>
          )}
        </dd>
        <dt>{t("This machine's address")}</dt>
        <dd>{local ?? t('Unknown')}</dd>
        <dt>Proxy</dt>
        <dd>{proxy ?? t('Not used')}</dd>
        <dt>HTTP</dt>
        <dd>{version}</dd>
        <dt>TLS</dt>
        <dd>
          {tls ? (
            <span className={tls.verifyError ? styles.bad : styles.good}>
              <Icon size={12} aria-hidden />
              {tls.version}, {tls.cipher}
            </span>
          ) : (
            t('Not encrypted')
          )}
          {tls?.verifyError && <div className={styles.bad}>{tls.verifyError}</div>}
        </dd>
        {client && (
          <>
            <dt>{t('Client certificate')}</dt>
            <dd>
              {own ? (
                <>
                  {own.subject || t('Unnamed certificate')}
                  <Problems certificate={own} />
                </>
              ) : (
                <div className={styles.warn}>
                  <TriangleAlert size={12} aria-hidden />{' '}
                  {t('The server asked, and no certificate matches this address')}
                </div>
              )}
            </dd>
          </>
        )}
      </dl>
      {own && <Certificate certificate={own} title={t('Client certificate sent')} />}
      {tls?.certificates.map((certificate) => (
        <Certificate key={certificate.sha256} certificate={certificate} />
      ))}
    </>
  );
}

const DAY = 24 * 3600 * 1000;

function describe(problem: CertificateProblem, { validTo }: CertificateView): string {
  const names: Record<CertificateProblem, () => string> = {
    selfSigned: () => t('Self-signed, not vouched for by any CA'),
    expired: () => t('Expired'),
    notYetValid: () => t("Not valid yet, or this machine's clock is wrong"),
    expiresSoon: () => t('Expires soon, on {day}', { day: day(validTo) }),
    wrongHost: () => t('Not issued for this address'),
  };
  return names[problem]();
}

const day = (at: number) => formatDate(at, { dateStyle: 'medium' });

export function Problems({ certificate }: { certificate: CertificateView }) {
  return certificate.problems.map((problem) => (
    <div key={problem} className={styles.warn}>
      <TriangleAlert size={12} aria-hidden /> {describe(problem, certificate)}
    </div>
  ));
}

function Certificate({ certificate, title }: { certificate: CertificateView; title?: string }) {
  const { subject, issuer, serial, validFrom, validTo, altNames, sha256, problems } = certificate;
  const length = Math.round((validTo - validFrom) / DAY);
  return (
    <details open={problems.length > 0} className={styles.certificate}>
      <summary>
        {title && <span className={styles.note}>{title} </span>}
        {subject || t('Unnamed certificate')}
        {problems.length > 0 && <TriangleAlert size={12} role="img" aria-label={t('Warnings')} />}
      </summary>
      <div className={styles.inside}>
        <Problems certificate={certificate} />
        <dl className={`${styles.facts} selectable`}>
          <dt>{t('Issuer')}</dt>
          <dd>{issuer}</dd>
          <dt>{t('Valid')}</dt>
          <dd>
            {day(validFrom)} – {day(validTo)}{' '}
            <span className={styles.note}>
              {t('({count} {count:day|days})', { count: formatNumber(length) })}
            </span>
          </dd>
          {altNames.length > 0 && (
            <>
              <dt>{t('Used for')}</dt>
              <dd>{altNames.join(', ')}</dd>
            </>
          )}
          <dt>{t('Serial number')}</dt>
          <dd className="mono">{serial}</dd>
          <dt>SHA-256</dt>
          <dd className="mono">{sha256}</dd>
        </dl>
      </div>
    </details>
  );
}
