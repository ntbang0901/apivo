import { Copy, Eye, EyeOff } from 'lucide-react';
import { use, useState } from 'react';
import type { BodyPreview, HopView } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { useHeld } from '@/state/held';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import { Segmented } from '@/ui/Toggle';
import { Connection } from './Connection';
import styles from './HopDetails.module.css';
import { Masked, ShowSecrets } from './Masked';
import { Pairs } from './Pairs';
import { hasSecret, rawRequest, rawResponse } from './raw';
import { Timeline } from './Timeline';

interface Props {
  hop: HopView;
  /** Kèm phần đầu của body nhận được, dùng ở nơi không có khung response bên cạnh. */
  withReceivedBody?: boolean | undefined;
}

interface RowProps extends Props {
  open: boolean;
  /** Phân biệt các lượt trong cùng một tab, để nhớ lượt nào đang mở. */
  name?: string;
}

/** Một lượt đi về, bấm vào thì mở chi tiết. */
export function HopRow({ hop, open: initial, name = '', withReceivedBody }: RowProps) {
  const [open, setOpen] = useHeld(`hop ${name}`, initial);
  const { method, response, timings } = hop;
  const url = use(ShowSecrets) ? hop.url : (hop.maskedUrl ?? hop.url);
  return (
    <details
      open={open}
      onToggle={({ currentTarget }) => setOpen(currentTarget.open)}
      className={styles.hop}
    >
      <summary className={styles.title}>
        <MethodLabel method={method} />
        <span className={styles.url} title={url}>
          {url}
        </span>
        {response && <StatusBadge status={response.status} />}
        <span className={styles.time}>{formatMs(timings.total)}</span>
      </summary>
      <div className={styles.inside}>
        <HopDetails hop={hop} name={name} withReceivedBody={withReceivedBody} />
      </div>
    </details>
  );
}

export function HopDetails({
  hop,
  name = '',
  withReceivedBody = false,
}: Props & Pick<RowProps, 'name'>) {
  const [view, setView] = useHeld<'parts' | 'raw'>(`hop view ${name}`, 'parts');
  return (
    <>
      <div className={styles.head}>
        <div className={`${styles.address} mono selectable`}>
          <Masked value={hop.url} masked={hop.maskedUrl}>
            {(url) => url}
          </Masked>
        </div>
        <Segmented
          label={t('Cách xem lượt này')}
          value={view}
          options={[
            { value: 'parts', label: t('Từng phần') },
            { value: 'raw', label: t('Nguyên văn') },
          ]}
          onChange={setView}
        />
      </div>
      {view === 'raw' ? <Raw hop={hop} /> : <Parts hop={hop} withReceivedBody={withReceivedBody} />}
    </>
  );
}

function Parts({ hop, withReceivedBody }: Required<Props>) {
  const { response, timings, connection, version, headers, body } = hop;
  return (
    <>
      <Timeline timings={timings} reused={connection?.reused ?? false} />
      {connection && (
        <section className={styles.block}>
          <h3 className={styles.heading}>{t('Kết nối')}</h3>
          <Connection connection={connection} version={version} />
        </section>
      )}
      <Pairs title={t('Header đã gửi')} pairs={headers} />
      <BodyBlock title={t('Body đã gửi')} body={body} />
      {response && <Pairs title={t('Header nhận được')} pairs={response.headers} />}
      {response && withReceivedBody && (
        <BodyBlock title={t('Body nhận được')} body={response.body} />
      )}
    </>
  );
}

export function BodyBlock({ title, body }: { title: string; body: BodyPreview }) {
  if (!body.bytes) return null;
  return (
    <section className={styles.block}>
      <h3 className={styles.heading}>
        {title} <span className={styles.note}>{formatBytes(body.bytes)}</span>
      </h3>
      {body.text === null ? (
        <p className={styles.note}>{t('Nội dung này không phải là chữ')}</p>
      ) : (
        <Masked value={body.text} masked={body.masked}>
          {(text) => (
            <pre className={`${styles.text} selectable`}>
              {text}
              {body.truncated && '…'}
            </pre>
          )}
        </Masked>
      )}
    </section>
  );
}

/** Đúng những dòng đã đi trên đường truyền. Chép ra thì cũng chỉ có những gì đang hiện. */
function Raw({ hop }: { hop: HopView }) {
  const isUnmasked = use(ShowSecrets);
  const [isOpen, setOpen] = useState(false);
  const open = isUnmasked || isOpen;
  const { version, response } = hop;
  const isPacked = response?.headers.some(({ name }) => /^content-encoding$/i.test(name));
  const messages = [
    { title: t('Đã gửi'), text: rawRequest(hop, open) },
    { title: t('Đã nhận'), text: rawResponse(hop, open) },
  ];
  return (
    <>
      {version === 'HTTP/2' && (
        <p className={styles.note}>
          {t('HTTP/2 truyền ở dạng nhị phân. Đây là nội dung tương đương, viết thành chữ.')}
        </p>
      )}
      {messages.map(({ title, text }, index) =>
        text ? (
          <section key={title} aria-label={title} className={styles.block}>
            <h3 className={styles.heading}>
              {title}
              <span className={styles.tools}>
                {index === 0 && !isUnmasked && hasSecret(hop) && (
                  <IconButton
                    label={open ? t('Che giá trị') : t('Hiện giá trị')}
                    icon={open ? EyeOff : Eye}
                    size="sm"
                    onClick={() => setOpen(!open)}
                  />
                )}
                <IconButton
                  label={t('Chép')}
                  icon={Copy}
                  size="sm"
                  onClick={() => void copyText(text)}
                />
              </span>
            </h3>
            <pre className={`${styles.text} selectable`}>{text}</pre>
            {index === 1 && isPacked && (
              <p className={styles.note}>{t('Body ở đây đã được giải nén.')}</p>
            )}
          </section>
        ) : null,
      )}
    </>
  );
}
