import type { ReactNode } from 'react';
import type { ConsoleBody, TrafficSource } from '@/engine/api';
import { Masked } from '@/features/parts/Masked';
import { readable } from '@/features/parts/readable';
import { sentence, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import { LongText } from '@/ui/LongText';
import { ValueTree } from '@/ui/ValueTree';
import styles from './EntryRow.module.css';

/** Longer than this many characters is folded, so one line does not push the whole screen away. */
const LONG = 600;

/** The main content of one line. */
export function Message({ body }: { body: ConsoleBody }): ReactNode {
  switch (body.type) {
    case 'log':
      return (
        <Masked value={body.values} masked={body.masked}>
          {(values) =>
            values.flatMap(readable).map((value, index) => (
              <span key={index} className={styles.value}>
                <ValueTree value={value} bare />
              </span>
            ))
          }
        </Masked>
      );
    case 'warning':
      return <LongText text={sentence(body.text)} limit={LONG} />;
    case 'scriptError':
      return (
        <>
          <span className={styles.about}>
            {body.problem.phase === 'beforeRequest'
              ? t('{owner} pre-request script', { owner: body.problem.owner })
              : t('{owner} post-response script', { owner: body.problem.owner })}
          </span>{' '}
          <LongText text={`${body.problem.name}: ${body.problem.message}`} limit={LONG} />
        </>
      );
    case 'query':
      return <Query {...body} />;
    case 'keystore':
      return <Keystore {...body} />;
    case 'testFailed':
      return (
        <>
          {body.test.name}
          {body.test.message && (
            <span className={styles.about}>
              : <LongText text={body.test.message} limit={LONG} />
            </span>
          )}
        </>
      );
    case 'traffic':
      return <Traffic {...body} />;
  }
}

function Query({
  dataset,
  source,
  sql,
  rows,
  elapsed,
  error,
}: Extract<ConsoleBody, { type: 'query' }>) {
  return (
    <>
      <span className={styles.about}>{source ? `${dataset} / ${source}` : dataset}</span>{' '}
      <LongText text={sql} limit={LONG} />{' '}
      {error ? (
        <span className={styles.failure}>{sentence(error)}</span>
      ) : (
        <span className={styles.about}>
          {t('{count} {count:row|rows}', { count: rows ?? 0 })} · {formatMs(elapsed)}
        </span>
      )}
    </>
  );
}

function Keystore({
  store,
  item,
  what,
  status,
  elapsed,
  error,
}: Extract<ConsoleBody, { type: 'keystore' }>) {
  return (
    <>
      <span className={styles.about}>{item ? `${store} → ${item}` : store}</span>{' '}
      <LongText text={what} limit={LONG} />{' '}
      {status !== null && <span className={styles.about}>{status}</span>}{' '}
      {error && <span className={styles.failure}>{sentence(error)}</span>}{' '}
      <span className={styles.about}>{formatMs(elapsed)}</span>
    </>
  );
}

function Traffic({ hops, error, source }: Extract<ConsoleBody, { type: 'traffic' }>) {
  const last = hops.at(-1);
  const total = hops.reduce((sum, { timings }) => sum + timings.total, 0);
  return (
    <span className={styles.traffic}>
      {last && <MethodLabel method={last.method} />}
      {last && (
        <span className={styles.url}>
          <Masked value={last.url} masked={last.maskedUrl}>
            {(url) => <LongText text={url} limit={LONG} />}
          </Masked>
        </span>
      )}
      {last?.response && <StatusBadge status={last.response.status} />}
      {error && <span className={styles.failure}>{sentence(error.message)}</span>}
      {hops.length > 0 && <span className={styles.about}>{formatMs(total)}</span>}
      {source !== 'request' && <span className={styles.about}>{sourceName(source)}</span>}
      {hops.length > 1 && (
        <span className={styles.about}>
          {t('{count} {count:round trip|round trips}', { count: hops.length })}
        </span>
      )}
    </span>
  );
}

const sourceName = (source: TrafficSource) =>
  ({
    request: '',
    login: t('to sign in'),
    script: t('sent by a script'),
    nested: t('another request run by a script'),
    token: t('to get a token'),
  })[source];
