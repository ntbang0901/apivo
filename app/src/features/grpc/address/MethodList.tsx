import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { FileCode, RotateCw } from 'lucide-react';
import { type KeyboardEvent, useEffect, useId, useMemo, useRef, useState } from 'react';
import type { GrpcDefinitionView, GrpcMethod } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import { SearchField } from '@/ui/TextField';
import { withScheme } from '../address';
import { readDefinition } from '../definitions';
import { kindName } from '../kinds';
import { fillSample } from '../message/sample';
import styles from './MethodPicker.module.css';
import { type Row, rowsOf } from './rows';

const HEIGHT = { service: 26, method: 40 };

interface Props {
  id: string;
  chosen: string;
  view: GrpcDefinitionView | null;
  loading: boolean;
  failed: string | null;
  onDone: () => void;
}

/** The search box, methods grouped by service, and where the list comes from. */
export function MethodList({ id, chosen, view, loading, failed, onDone }: Props) {
  const [query, setQuery] = useState('');
  const { rows, methods, best } = useMemo(() => rowsOf(view, query, chosen), [view, query, chosen]);
  /** The row the user moved to, `null` while still on the preselected one. */
  const [moved, setActive] = useState<number | null>(null);
  const active = Math.min(moved ?? best, Math.max(0, methods.length - 1));
  const box = useRef<HTMLDivElement>(null);
  const listId = useId();
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => ('method' in (rows[index] as Row) ? HEIGHT.method : HEIGHT.service),
    initialRect: { width: 420, height: 360 },
    overscan: 8,
  });
  const choose = (path: string, method?: GrpcMethod) => {
    editDoc<'grpc'>(id, { method: path });
    onDone();
    if (method) void fillSample(id, method);
  };
  const rowOf = (method: number) =>
    rows.findIndex((row) => 'method' in row && row.index === method);
  const move = (to: number) => {
    const next = Math.max(0, Math.min(to, methods.length - 1));
    setActive(next);
    list.scrollToIndex(rowOf(next));
  };
  const count = rows.length;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the definition is read again on every return to the window, so only scroll when the list really differs
  useEffect(() => {
    if (count && moved === null) list.scrollToIndex(rowOf(best), { align: 'center' });
  }, [best, count, query]);
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'ArrowDown') move(active + 1);
    else if (event.key === 'ArrowUp') move(active - 1);
    else if (event.key === 'Enter') {
      const found = methods[active];
      if (found) choose(found.path, found);
      // With a list present the typed text is a search, not a method name.
      else if (query.trim() && !view?.services.length) choose(query.trim());
    } else return;
    event.preventDefault();
  };
  return (
    <div className={styles.picker}>
      <SearchField
        label={t('Search methods')}
        value={query}
        onChange={(text) => {
          setQuery(text);
          setActive(null);
        }}
        onKeyDown={onKeyDown}
        aria-controls={listId}
        aria-activedescendant={methods[active] ? `${listId}-${active}` : undefined}
        autoFocus
        className={styles.search}
      />
      {(view?.error ?? failed) && (
        <p className={clsx(styles.note, styles.error)}>{sentence(view?.error ?? failed ?? '')}</p>
      )}
      <RetryOtherWay id={id} view={view} />
      {!!view?.problems.length && (
        <p className={clsx(styles.note, styles.error)}>
          {t('The definition has {count} {count:problem|problems}, see the Definition section.', {
            count: view.problems.length,
          })}
        </p>
      )}
      <div ref={box} id={listId} role="listbox" aria-label={t('Methods')} className={styles.list}>
        <div role="presentation" style={{ height: list.getTotalSize() }} className={styles.space}>
          {list.getVirtualItems().map(({ index, start }) => {
            const row = rows[index] as Row;
            const place = { transform: `translateY(${start}px)` };
            if (!('method' in row)) {
              return (
                <div
                  key={row.service}
                  role="presentation"
                  className={styles.service}
                  style={place}
                  title={row.comment || undefined}
                >
                  {row.service}
                </div>
              );
            }
            const { method } = row;
            return (
              // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled by the search box
              <div
                key={method.path}
                id={`${listId}-${row.index}`}
                role="option"
                tabIndex={-1}
                aria-selected={row.index === active}
                className={clsx(styles.row, method.path === chosen && styles.current)}
                style={place}
                onClick={() => choose(method.path, method)}
                onPointerMove={() => setActive(row.index)}
              >
                <span className={styles.line}>
                  <span className={styles.method}>{method.path.split('/').at(-1)}</span>
                  <span className={styles.kind}>
                    {method.deprecated && <span className={styles.old}>{t('deprecated')}</span>}
                    {kindName(method.kind)}
                  </span>
                </span>
                <span className={styles.comment}>{method.comment.split('\n')[0]}</span>
              </div>
            );
          })}
        </div>
        {/* When there is already a sentence saying why there is no list, do not point to yet more ways. */}
        {!methods.length && (loading || !(view?.error ?? failed)) && (
          <Nothing loading={loading} query={query} known={!!view?.services.length} />
        )}
      </div>
      {!view?.services.length && query.trim() && (
        <Button size="sm" variant="ghost" onClick={() => choose(query.trim())}>
          {t('Use “{name}” as the method name', { name: query.trim() })}
        </Button>
      )}
      <footer className={styles.footer}>
        <span className={styles.source}>{sourceOf(view)}</span>
        <Button
          size="sm"
          variant="ghost"
          icon={RotateCw}
          disabled={loading}
          onClick={() => void readDefinition(id, { ask: true, refresh: true })}
        >
          {t('Reload')}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          icon={FileCode}
          onClick={() => {
            onDone();
            showSection('grpc', id, 'definition');
          }}
        >
          {t('Choose a .proto file')}
        </Button>
      </footer>
    </div>
  );
}

/** If asking the server failed because of a wrong TLS choice, switch the scheme and ask again at once. */
function RetryOtherWay({ id, view }: { id: string; view: GrpcDefinitionView | null }) {
  const kind = view?.hint?.kind;
  if (view?.address.variable || (kind !== 'useTls' && kind !== 'usePlain')) return null;
  const tls = kind === 'useTls';
  return (
    <Button
      size="sm"
      variant="primary"
      className={styles.retry}
      onClick={() => {
        editDoc<'grpc'>(id, ({ url }) => ({ url: withScheme(url, tls) }));
        void readDefinition(id, { ask: true });
      }}
    >
      {tls ? t('Retry with TLS') : t('Retry without TLS')}
    </Button>
  );
}

function Nothing({ loading, query, known }: { loading: boolean; query: string; known: boolean }) {
  if (loading) {
    return (
      <p className={styles.note}>
        <BusyLine size={14}>{t('Reading the method list…')}</BusyLine>
      </p>
    );
  }
  if (known && query) return <p className={styles.note}>{t('No method matches')}</p>;
  return (
    <p className={styles.note}>
      {t(
        'No method list yet. Enter the address of a server with reflection, or choose a .proto file.',
      )}
    </p>
  );
}

/** Where the list is coming from. */
function sourceOf(view: GrpcDefinitionView | null): string {
  if (!view?.services.length) return '';
  if (view.source === 'files') {
    return view.from ? t('From the files of {name}', { name: view.from }) : t('From .proto files');
  }
  return view.fetchedAt
    ? t('From the server, {when}', { when: formatAgo(view.fetchedAt) })
    : t('From the server');
}
