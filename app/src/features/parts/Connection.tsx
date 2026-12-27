import { Lock, LockOpen, Repeat, TriangleAlert } from 'lucide-react';
import type { CertificateProblem, CertificateView, ConnectionView } from '@/engine/api';
import { formatDate, formatNumber, t } from '@/i18n';
import styles from './Connection.module.css';

interface Props {
  connection: ConnectionView;
  /** Phiên bản HTTP đã dùng. */
  version: string;
  /** Chỉ nói tên chứng chỉ của server và những cảnh báo. */
  brief?: boolean;
}

/** Đã nối từ đâu tới đâu, bằng gì. */
export function Connection({ connection, version, brief = false }: Props) {
  const { local, remote, reused, proxy, tls, mock } = connection;
  const [leaf] = tls?.certificates ?? [];
  const client = tls?.client;
  const own = client?.certificate;
  const Icon = tls?.verifyError ? LockOpen : Lock;
  return (
    <>
      <dl className={`${styles.facts} selectable`}>
        {mock && (
          <>
            <dt>{t('Trả lời bởi')}</dt>
            <dd>{t('mock «{name}» trên máy này, không tới server thật', { name: mock })}</dd>
          </>
        )}
        <dt>{proxy ? t('Địa chỉ proxy') : t('Địa chỉ server')}</dt>
        <dd>
          {remote ?? t('Không rõ')}
          {reused && (
            <span className={styles.tag}>
              <Repeat size={11} aria-hidden /> {t('dùng lại kết nối cũ')}
            </span>
          )}
        </dd>
        <dt>{t('Địa chỉ máy này')}</dt>
        <dd>{local ?? t('Không rõ')}</dd>
        <dt>Proxy</dt>
        <dd>{proxy ?? t('Không dùng')}</dd>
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
            t('Không mã hóa')
          )}
          {tls?.verifyError && <div className={styles.bad}>{tls.verifyError}</div>}
        </dd>
        {client && (
          <>
            <dt>{t('Chứng chỉ client')}</dt>
            <dd>
              {own ? (
                <>
                  {own.subject || t('Chứng chỉ không tên')}
                  <Problems certificate={own} />
                </>
              ) : (
                <div className={styles.warn}>
                  <TriangleAlert size={12} aria-hidden />{' '}
                  {t('Server có hỏi nhưng không có chứng chỉ nào khớp địa chỉ này')}
                </div>
              )}
            </dd>
          </>
        )}
        {brief && leaf && (
          <>
            <dt>{t('Chứng chỉ')}</dt>
            <dd>
              {leaf.subject || t('Chứng chỉ không tên')}
              <Problems certificate={leaf} />
            </dd>
          </>
        )}
      </dl>
      {!brief && own && <Certificate certificate={own} title={t('Chứng chỉ client đã gửi')} />}
      {!brief &&
        tls?.certificates.map((certificate) => (
          <Certificate key={certificate.sha256} certificate={certificate} />
        ))}
    </>
  );
}

const DAY = 24 * 3600 * 1000;

function describe(problem: CertificateProblem, { validTo }: CertificateView): string {
  const names: Record<CertificateProblem, () => string> = {
    selfSigned: () => t('Tự ký, không có CA nào đứng ra bảo đảm'),
    expired: () => t('Đã hết hạn'),
    notYetValid: () => t('Chưa tới ngày có hiệu lực, hoặc đồng hồ máy bị sai'),
    expiresSoon: () => t('Sắp hết hạn, vào {day}', { day: day(validTo) }),
    wrongHost: () => t('Không cấp cho địa chỉ này'),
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
        {subject || t('Chứng chỉ không tên')}
        {problems.length > 0 && <TriangleAlert size={12} role="img" aria-label={t('Cảnh báo')} />}
      </summary>
      <div className={styles.inside}>
        <Problems certificate={certificate} />
        <dl className={`${styles.facts} selectable`}>
          <dt>{t('Bên cấp')}</dt>
          <dd>{issuer}</dd>
          <dt>{t('Hiệu lực')}</dt>
          <dd>
            {day(validFrom)} – {day(validTo)}{' '}
            <span className={styles.note}>
              {t('({count} ngày)', { count: formatNumber(length) })}
            </span>
          </dd>
          {altNames.length > 0 && (
            <>
              <dt>{t('Dùng cho')}</dt>
              <dd>{altNames.join(', ')}</dd>
            </>
          )}
          <dt>{t('Số seri')}</dt>
          <dd className="mono">{serial}</dd>
          <dt>SHA-256</dt>
          <dd className="mono">{sha256}</dd>
        </dl>
      </div>
    </details>
  );
}
