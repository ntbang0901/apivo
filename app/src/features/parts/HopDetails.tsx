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
  /** With the start of the received body, used where there is no response pane beside it. */
  withReceivedBody?: boolean | undefined;
}

interface RowProps extends Props {
  open: boolean;
  /** Tells apart the round trips within one tab, to remember which one is open. */
  name?: string;
}

/** One round trip; click to open its details. */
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
          label={t('How to view this exchange')}
          value={view}
          options={[
            { value: 'parts', label: t('By part') },
            { value: 'raw', label: t('Raw') },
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
          <h3 className={styles.heading}>{t('Connection')}</h3>
          <Connection connection={connection} version={version} />
        </section>
      )}
      <Pairs title={t('Headers sent')} pairs={headers} />
      <BodyBlock title={t('Body sent')} body={body} />
      {response && <Pairs title={t('Headers received')} pairs={response.headers} />}
      {response && withReceivedBody && (
        <BodyBlock title={t('Body received')} body={response.body} />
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
        <p className={styles.note}>{t("This content isn't text")}</p>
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

/** Exactly the lines that went over the wire. Copying gives only what is shown. */
function Raw({ hop }: { hop: HopView }) {
  const isUnmasked = use(ShowSecrets);
  const [isOpen, setOpen] = useState(false);
  const open = isUnmasked || isOpen;
  const { version, response } = hop;
  const isPacked = response?.headers.some(({ name }) => /^content-encoding$/i.test(name));
  const messages = [
    { title: t('Sent'), text: rawRequest(hop, open) },
    { title: t('Received'), text: rawResponse(hop, open) },
  ];
  return (
    <>
      {version === 'HTTP/2' && (
        <p className={styles.note}>
          {t('HTTP/2 travels in binary form. This is the same content written as text.')}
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
                    label={open ? t('Hide value') : t('Show value')}
                    icon={open ? EyeOff : Eye}
                    size="sm"
                    onClick={() => setOpen(!open)}
                  />
                )}
                <IconButton
                  label={t('Copy')}
                  icon={Copy}
                  size="sm"
                  onClick={() => void copyText(text)}
                />
              </span>
            </h3>
            <pre className={`${styles.text} selectable`}>{text}</pre>
            {index === 1 && isPacked && (
              <p className={styles.note}>{t('The body here has been decompressed.')}</p>
            )}
          </section>
        ) : null,
      )}
    </>
  );
}
