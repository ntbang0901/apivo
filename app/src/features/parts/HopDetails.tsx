import { Lock, LockOpen, Repeat } from 'lucide-react';
import type { BodyPreview, CertificateView, ConnectionView, HopView } from '@/engine/api';
import { formatDate, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import styles from './HopDetails.module.css';
import { Pairs } from './Pairs';
import { Timeline } from './Timeline';

/** Một lượt đi về, bấm vào thì mở chi tiết. */
export function HopRow({ hop, open }: { hop: HopView; open: boolean }) {
  const { method, url, response, timings } = hop;
  return (
    <details open={open} className={styles.hop}>
      <summary className={styles.title}>
        <MethodLabel method={method} />
        <span className={styles.url} title={url}>
          {url}
        </span>
        {response && <StatusBadge status={response.status} />}
        <span className={styles.time}>{formatMs(timings.total)}</span>
      </summary>
      <div className={styles.inside}>
        <HopDetails hop={hop} />
      </div>
    </details>
  );
}

interface Props {
  hop: HopView;
  /** Kèm phần đầu của body nhận được, dùng ở nơi không có khung response bên cạnh. */
  withReceivedBody?: boolean;
}

export function HopDetails({ hop, withReceivedBody = false }: Props) {
  const { response, timings, connection, version, headers, body } = hop;
  return (
    <>
      <Timeline timings={timings} />
      {connection && <Connection connection={connection} version={version} />}
      <Pairs title={t('Header đã gửi')} pairs={headers} />
      <Body title={t('Body đã gửi')} body={body} />
      {response && <Pairs title={t('Header nhận được')} pairs={response.headers} />}
      {response && withReceivedBody && <Body title={t('Body nhận được')} body={response.body} />}
    </>
  );
}

function Body({ title, body }: { title: string; body: BodyPreview }) {
  if (!body.bytes) return null;
  return (
    <section className={styles.block}>
      <h3 className={styles.heading}>
        {title} <span className={styles.note}>{formatBytes(body.bytes)}</span>
      </h3>
      {body.text === null ? (
        <p className={styles.note}>{t('Nội dung này không phải là chữ')}</p>
      ) : (
        <pre className={`${styles.text} selectable`}>
          {body.text}
          {body.truncated && '…'}
        </pre>
      )}
    </section>
  );
}

function Connection({ connection, version }: { connection: ConnectionView; version: string }) {
  const { remote, reused, proxy, tls } = connection;
  return (
    <section className={styles.block}>
      <h3 className={styles.heading}>{t('Kết nối')}</h3>
      <dl className={`${styles.facts} selectable`}>
        <dt>{t('Server')}</dt>
        <dd>
          {remote ?? t('Không rõ')}
          {reused && (
            <span className={styles.tag}>
              <Repeat size={11} aria-hidden /> {t('dùng lại kết nối cũ')}
            </span>
          )}
        </dd>
        <dt>HTTP</dt>
        <dd>{version}</dd>
        {proxy && (
          <>
            <dt>Proxy</dt>
            <dd>{proxy}</dd>
          </>
        )}
        <dt>TLS</dt>
        <dd>
          {tls ? (
            <span className={tls.verifyError ? styles.bad : styles.good}>
              {tls.verifyError ? (
                <LockOpen size={12} aria-hidden />
              ) : (
                <Lock size={12} aria-hidden />
              )}
              {tls.version}, {tls.cipher}
            </span>
          ) : (
            t('Không mã hóa')
          )}
          {tls?.verifyError && <div className={styles.bad}>{tls.verifyError}</div>}
        </dd>
      </dl>
      {tls?.certificates.map((certificate) => (
        <Certificate key={certificate.sha256} certificate={certificate} />
      ))}
    </section>
  );
}

function Certificate({ certificate }: { certificate: CertificateView }) {
  const day = (at: number) => formatDate(at, { dateStyle: 'medium' });
  const { subject, issuer, validFrom, validTo, altNames, sha256 } = certificate;
  return (
    <details className={styles.certificate}>
      <summary>{subject || t('Chứng chỉ không tên')}</summary>
      <dl className={`${styles.facts} selectable`}>
        <dt>{t('Bên cấp')}</dt>
        <dd>{issuer}</dd>
        <dt>{t('Hiệu lực')}</dt>
        <dd className={validTo < Date.now() ? styles.bad : undefined}>
          {day(validFrom)} – {day(validTo)}
        </dd>
        {altNames.length > 0 && (
          <>
            <dt>{t('Dùng cho')}</dt>
            <dd>{altNames.join(', ')}</dd>
          </>
        )}
        <dt>SHA-256</dt>
        <dd className="mono">{sha256}</dd>
      </dl>
    </details>
  );
}
