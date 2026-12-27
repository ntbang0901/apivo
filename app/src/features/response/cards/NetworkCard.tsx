import { Globe, GlobeLock, TriangleAlert } from 'lucide-react';
import { Fragment, type ReactNode } from 'react';
import type { ConnectionView, SendReport } from '@/engine/api';
import { Problems } from '@/features/parts/Connection';
import { formatDate, formatNumber, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { certificateProblem } from '../certificate';
import { CopyValue } from './CopyValue';
import styles from './cards.module.css';

const DAY = 24 * 3600 * 1000;
/** Còn ít ngày hơn thế này thì ngày hết hạn được tô màu cảnh báo. */
const SOON = 30;

export function NetworkCard({ report, onMore }: { report: SendReport; onMore: () => void }) {
  const last = report.hops.at(-1);
  const connection = last?.connection;
  if (!connection) return <p>{t('Chưa nối được tới server.')}</p>;
  const isOdd = certificateProblem(connection);
  const Icon = isOdd ? TriangleAlert : connection.tls ? GlobeLock : Globe;
  return (
    <div className={styles.card}>
      <div className={styles.head}>
        <strong>
          <Icon size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
          {t('Kết nối')}
        </strong>
      </div>
      <Warnings connection={connection} />
      <Facts>
        {connection.mock && (
          <Fact name={t('Trả lời bởi')}>
            {t('mock «{name}» trên máy này, không tới server thật', { name: connection.mock })}
          </Fact>
        )}
        <Fact name={t('Phiên bản HTTP')}>{last.version}</Fact>
        <Fact name={t('Địa chỉ máy này')}>{connection.local ?? t('Không rõ')}</Fact>
        <Fact name={connection.proxy ? t('Địa chỉ proxy') : t('Địa chỉ server')}>
          {connection.remote ?? t('Không rõ')}
        </Fact>
        {connection.proxy && <Fact name="Proxy">{connection.proxy}</Fact>}
      </Facts>
      {connection.reused && (
        <p className={styles.advice}>{t('Lần gửi này dùng lại kết nối cũ.')}</p>
      )}
      <Security connection={connection} />
      <div>
        <Button size="sm" onClick={onMore}>
          {t('Xem mục Mạng')}
        </Button>
      </div>
    </div>
  );
}

function Warnings({ connection: { tls } }: { connection: ConnectionView }) {
  const [leaf] = tls?.certificates ?? [];
  const own = tls?.client?.certificate;
  return (
    <>
      {tls?.verifyError && <p className={styles.warn}>{tls.verifyError}</p>}
      {leaf && <Problems certificate={leaf} />}
      {own && <Problems certificate={own} />}
      {tls?.client && !own && (
        <p className={styles.warn}>
          {t('Server có hỏi nhưng không có chứng chỉ nào khớp địa chỉ này')}
        </p>
      )}
    </>
  );
}

function Security({ connection: { tls } }: { connection: ConnectionView }) {
  if (!tls) return <p className={styles.advice}>{t('Không mã hóa')}</p>;
  const [leaf] = tls.certificates;
  const own = tls.client?.certificate;
  const left = leaf ? Math.floor((leaf.validTo - Date.now()) / DAY) : 0;
  const until = leaf ? formatDate(leaf.validTo, { dateStyle: 'medium' }) : '';
  return (
    <>
      <Facts>
        <Fact name={t('Giao thức TLS')}>{tls.version}</Fact>
        <Fact name={t('Bộ mã hóa')} text={tls.cipher}>
          {breakable(tls.cipher)}
        </Fact>
      </Facts>
      {leaf && (
        <Facts>
          <Fact name={t('Chứng chỉ cấp cho')}>{leaf.subject || t('Chứng chỉ không tên')}</Fact>
          <Fact name={t('Nơi cấp')}>{leaf.issuer}</Fact>
          <Fact name={t('Hết hạn')} text={until} isSoon={left < SOON}>
            {until}
            {left >= 0 && <small>{t('còn {count} ngày', { count: formatNumber(left) })}</small>}
          </Fact>
        </Facts>
      )}
      {own && (
        <Facts>
          <Fact name={t('Chứng chỉ client')}>{own.subject || t('Chứng chỉ không tên')}</Fact>
        </Facts>
      )}
    </>
  );
}

/** Tên bộ mã hóa không có khoảng trắng, nên chỉ cho nó xuống dòng sau mỗi dấu gạch dưới. */
const breakable = (name: string) =>
  name.split('_').map((part, index) => (
    <Fragment key={index}>
      {index > 0 && (
        <>
          _<wbr />
        </>
      )}
      {part}
    </Fragment>
  ));

const Facts = ({ children }: { children: ReactNode }) => (
  <dl className={styles.facts}>{children}</dl>
);

interface FactProps {
  name: string;
  text?: string;
  isSoon?: boolean;
  children: ReactNode;
}

function Fact({ name, text, isSoon = false, children }: FactProps) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>
        <CopyValue {...(text === undefined ? {} : { text })} className={isSoon ? styles.warn : ''}>
          {children}
        </CopyValue>
      </dd>
    </div>
  );
}
