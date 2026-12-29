import { Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { TrashItem } from '@/engine/api';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { purge } from './actions';
import { keepPicked, NOTHING, type Picked } from './pick';
import { useTrash } from './state';
import { TrashList } from './TrashList';
import { TrashPreview } from './TrashPreview';
import styles from './TrashView.module.css';

/** Everything deleted on this machine, from every workspace. */
export function TrashView() {
  const { items, problem, reload } = useTrash();
  const [query, setQuery] = useState('');
  const [workspace, setWorkspace] = useState<string | null>(null);
  const all = items ?? [];
  const workspaces = new Map(all.map((item) => [item.workspace, item.workspaceName]));
  // Restoring all of one workspace's things removes it from the picker, and the filter with it.
  const only = workspace && workspaces.has(workspace) ? workspace : null;
  const shown = useMemo(
    () =>
      (items ?? []).filter(
        (item) => (!only || item.workspace === only) && (!query || score(query, item.name) > 0),
      ),
    [items, only, query],
  );
  const [picked, setPicked] = usePicked(shown);
  const chosen = shown.filter(({ id }) => picked.ids.includes(id));
  // When the list reappears after filtering, focus must stay in the search box.
  const isJustOpened = useRef(true);
  useEffect(() => {
    if (items) isJustOpened.current = false;
  }, [items]);

  if (problem) {
    return (
      <Banner
        kind="error"
        actions={
          <Button size="sm" onClick={reload}>
            {t('Try again')}
          </Button>
        }
      >
        {problem}
      </Banner>
    );
  }
  if (!items) return null;
  if (!items.length) {
    return (
      <div className={styles.trash}>
        <EmptyState icon={Trash2} title={t('The trash is empty')}>
          {t(
            'Requests, folders, collections and environments you delete stay here so you can get them back.',
          )}
        </EmptyState>
      </div>
    );
  }
  return (
    <div className={styles.trash}>
      <div className={styles.bar}>
        <SearchField
          label={t('Search by name')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
        {workspaces.size > 1 && (
          <Select<string | null>
            label="Workspace"
            value={only}
            options={[
              { value: null, label: t('All workspaces') },
              ...[...workspaces].map(([value, label]) => ({ value, label })),
            ]}
            onChange={setWorkspace}
          />
        )}
        <Button
          icon={Trash2}
          className={styles.last}
          disabled={!shown.length}
          onClick={() => void purge(shown)}
        >
          {!shown.length || shown.length === items.length
            ? t('Empty trash…')
            : t('Delete the {count} shown…', { count: shown.length })}
        </Button>
      </div>
      {shown.length ? (
        <div className={styles.panes}>
          <TrashList
            items={shown}
            picked={picked}
            onPick={setPicked}
            takesFocus={isJustOpened.current}
          />
          <TrashPreview items={chosen} />
        </div>
      ) : (
        <EmptyState
          title={t('Nothing matches')}
          actions={
            <Button
              onClick={() => {
                setQuery('');
                setWorkspace(null);
              }}
            >
              {t('Clear filter')}
            </Button>
          }
        />
      )}
    </div>
  );
}

/** The selection is always among what is shown, even as the list changes. */
function usePicked(shown: TrashItem[]) {
  const [picked, setPicked] = useState<Picked>(NOTHING);
  const before = useRef<string[]>([]);
  const order = useMemo(() => shown.map(({ id }) => id), [shown]);
  const kept = useMemo(() => keepPicked(before.current, order, picked), [order, picked]);
  const choose = (next: Picked) => {
    before.current = order;
    setPicked(next);
  };
  return [kept, choose] as const;
}

export function TrashLabel() {
  return (
    <>
      <Trash2 size={14} aria-hidden />
      <span>{t('Trash')}</span>
    </>
  );
}
