import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowLeft, ChevronRight, Folder, KeyRound } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { KeystoreEntry, KeystoreView } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { Waiting } from '../../parts/Waiting';
import { useListing } from './listing';
import styles from './stores.module.css';

/** A place passed through, to go back to. */
export interface Level {
  at: string;
  name: string;
}

/** Inside a Vault secret the rows are its fields. */
export const isFields = (store: KeystoreView, at: string): boolean =>
  store.config.kind === 'hashiCorp' && at !== '' && !at.endsWith(':') && !at.endsWith('/');

interface Props {
  store: KeystoreView;
  path: Level[];
  onPath: (path: Level[]) => void;
  /** Selecting several: the places currently marked. */
  picked?: ReadonlyMap<string, string>;
  onPick: (entries: KeystoreEntry[], on: boolean) => void;
}

const ROW = 30;
const MANY = 200;

export function StoreBrowser({ store, path, onPath, picked, onPick }: Props) {
  const at = path.at(-1)?.at ?? '';
  const [query, setQuery] = useState('');
  const [round, setRound] = useState(0);
  const { listing, problem, busy, more } = useListing(store, at, query.trim(), round);
  const go = (next: Level[]) => {
    setQuery('');
    onPath(next);
  };
  const enter = (entry: KeystoreEntry) => {
    go([...path, { at: entry.place, name: entry.name }]);
  };
  // Picking one Vault place still means going inside to pick a field. Picking several marks whole secrets.
  const opens = (entry: KeystoreEntry) =>
    entry.folder || (!picked && store.config.kind === 'hashiCorp' && !isFields(store, at));
  const box = useRef<HTMLDivElement>(null);
  // The pressed button vanishes with the old list, so focus has to be put into the new one.
  useEffect(() => {
    if (listing && document.activeElement?.matches('body, [data-dialog]')) {
      box.current?.querySelector<HTMLElement>('button, [role="checkbox"]')?.focus();
    }
  }, [listing]);
  const entries = listing?.entries ?? [];
  const free = picked ? entries.filter((entry) => !entry.folder && entry.linked === null) : [];
  const taken = free.filter((entry) => picked?.has(entry.place)).length;
  const isMany = entries.length > MANY;
  const list = useVirtualizer({
    count: isMany ? entries.length : 0,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
  });
  const rows = list.getVirtualItems();
  const first = isMany ? (rows[0]?.index ?? 0) : 0;
  const end = isMany ? (rows.at(-1)?.index ?? -1) + 1 : entries.length;
  return (
    <div className={styles.browser}>
      <div className={styles.row}>
        <IconButton
          label={t('Back')}
          icon={ArrowLeft}
          size="sm"
          disabled={!path.length}
          onClick={() => go(path.slice(0, -1))}
        />
        <span className={styles.crumbs} title={path.map(({ name }) => name).join(' ')}>
          {path.length ? path.map(({ name }) => name).join(' › ') : store.name}
        </span>
        <span className={styles.space} />
        <SearchField
          label={t('Search by name')}
          value={query}
          onChange={setQuery}
          // Enter in the search box must not press the dialog's primary button.
          onKeyDown={(event) => event.key === 'Enter' && event.preventDefault()}
        />
      </div>
      {problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={() => setRound(round + 1)}>
              {t('Try again')}
            </Button>
          }
        >
          {problem}
        </Banner>
      )}
      {free.length > 1 && (
        <Checkbox
          label={
            listing?.next
              ? t('Select all {count} loaded', { count: free.length })
              : t('Select all {count} here', { count: free.length })
          }
          checked={taken === free.length}
          indeterminate={taken > 0 && taken < free.length}
          onChange={(on) => onPick(free, on)}
        />
      )}
      <div ref={box} className={styles.entries}>
        {!listing && !problem && <Waiting />}
        {listing && entries.length === 0 && (
          <p className={styles.about}>
            {query
              ? t('No matching names')
              : !at && store.config.kind === 'hashiCorp'
                ? t(
                    "This token can't list any KV mount. You can still type a secret's path into the item.",
                  )
                : t('Nothing here')}
          </p>
        )}
        <ul>
          {first > 0 && <li aria-hidden style={{ height: first * ROW }} />}
          {entries.slice(first, end).map((entry) => (
            <li key={entry.place} className={styles.entry}>
              {opens(entry) ? (
                <button type="button" className={styles.open} onClick={() => enter(entry)}>
                  {entry.folder ? (
                    <Folder size={14} aria-hidden />
                  ) : (
                    <KeyRound size={14} aria-hidden />
                  )}
                  <span className={styles.name} title={entry.name}>
                    {entry.name}
                  </span>
                  <ChevronRight size={14} aria-hidden />
                </button>
              ) : picked ? (
                entry.linked === null ? (
                  <Checkbox
                    label={entry.name}
                    checked={picked.has(entry.place)}
                    onChange={(on) => onPick([entry], on)}
                  />
                ) : (
                  <span className={styles.taken}>
                    {entry.name}
                    <span className={styles.about}>
                      {t('Already added: {name}', { name: entry.linked })}
                    </span>
                  </span>
                )
              ) : (
                <button type="button" className={styles.open} onClick={() => onPick([entry], true)}>
                  <KeyRound size={14} aria-hidden />
                  <span className={styles.name} title={entry.name}>
                    {entry.name}
                  </span>
                </button>
              )}
            </li>
          ))}
          {end < entries.length && (
            <li aria-hidden style={{ height: (entries.length - end) * ROW }} />
          )}
        </ul>
        {listing?.next && (
          <Button size="sm" busy={busy} onClick={more}>
            {t('Load more')}
          </Button>
        )}
      </div>
    </div>
  );
}
