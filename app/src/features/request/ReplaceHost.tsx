import { Variable } from 'lucide-react';
import { type MouseEvent, useEffect, useState } from 'react';
import { t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { Tooltip } from '@/ui/Tooltip';
import { undoable } from '../parts/undo';
import { readUrl, showUrl } from '../parts/url';
import { type HostVariable, swapped, swappedBack } from './hostVariable';
import styles from './ReplaceHost.module.css';

interface Props {
  id: string;
  url: string;
  host: HostVariable;
  busy: boolean;
}

/** Waits this long after typing before offering, so the button does not flicker. */
const RESTING = 700;

/**
 * A button in the address bar: replaces a hardcoded host with a variable of the same value. Never does it on
 * its own.
 */
export function ReplaceHost({ id, url, host, busy }: Props) {
  const [typedAt, setTypedAt] = useState(url);
  useEffect(() => {
    const timer = setTimeout(() => setTypedAt(url), RESTING);
    return () => clearTimeout(timer);
  }, [url]);
  const token = `{{${host.name}}}`;
  const change = (next: string) => editDoc<'request'>(id, (now) => readUrl(next, now));
  const replace = ({ currentTarget }: MouseEvent<HTMLElement>) => {
    if (busy) return;
    change(swapped(url, host));
    // The button vanishes right after, so focus returns to the address bar.
    currentTarget.closest('[data-address]')?.querySelector('textarea')?.focus();
    undoable(t('Host replaced with {name}', { name: token }), () => {
      const doc = docOf(id)?.doc;
      const back = doc?.kind === 'request' && swappedBack(showUrl(doc), host);
      if (back) change(back);
    });
  };
  if (typedAt !== url) return null;
  const button = (
    <button type="button" className={styles.offer} aria-disabled={busy} onClick={replace}>
      <Variable size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      {t('Replace host with')}
      <span className={styles.name}>{token}</span>
    </button>
  );
  return busy ? <Tooltip content={t('Sending, wait until it finishes')}>{button}</Tooltip> : button;
}
