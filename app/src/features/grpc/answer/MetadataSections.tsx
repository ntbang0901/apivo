import type { Pair } from '@/engine/api';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { EmptyState } from '@/ui/Notice';
import { PairTable } from '../../parts/PairTable';
import styles from './Answer.module.css';

/** A `-bin` value travels as base64, so show the readable text too when it is text. */
export function readable({ name, value, secret }: Pair): Pair {
  if (secret || !name.endsWith('-bin')) return { name, value, secret };
  try {
    const bytes = Uint8Array.from(atob(value), (char) => char.charCodeAt(0));
    const text = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    // Control bytes are not text.
    const isText = [...text].every((char) => char >= ' ' || '\t\n\r'.includes(char));
    return { name, value: isText ? `${value} (${text})` : value, secret };
  } catch {
    return { name, value, secret };
  }
}

function List({ id, part, empty }: { id: string; part: 'headers' | 'trailers'; empty: string }) {
  const pairs = useSends((state) => state.reports[id]?.response?.[part]);
  if (!pairs?.length) return <EmptyState title={empty} />;
  return (
    <div className={styles.pairs}>
      <PairTable pairs={pairs.map(readable)} />
    </div>
  );
}

export const MetadataSection = ({ id }: { id: string }) => (
  <List id={id} part="headers" empty={t('The server sent no metadata')} />
);

export const TrailersSection = ({ id }: { id: string }) => (
  <List id={id} part="trailers" empty={t('The server sent no trailers')} />
);
