import { FileUp, History, SearchX, Trash2, X } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { RunEntry } from '@/engine/api';
import { momentOf, useToday } from '@/features/parts/days';
import { Waiting } from '@/features/parts/Waiting';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import type { MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { aimAt, HISTORY } from '../aim';
import { exportMenu, importRun } from '../files';
import { List, stepTo } from '../List';
import { readList, useRuns } from '../runs';
import { stopRun } from '../start';
import { showRun } from '../tab';
import { stateWords } from '../words';
import { Entry } from './Entry';
import { Filters } from './Filters';
import styles from './RunList.module.css';
import { removeRuns } from './remove';
import { ANY, arrange, collectionOf, isAbout } from './table';

interface Props {
  /** Only runs touching this item. Missing means the whole workspace. */
  within?: string;
}

const keyOf = ({ id }: RunEntry) => String(id);

/** Past runs: filter, sort, reopen, export, delete. */
export function RunList({ within }: Props) {
  const list = useRuns((runs) => runs.list);
  const active = useRuns((runs) => runs.active);
  const nodes = useTree((state) => state.nodes);
  const [wanted, setWanted] = useState(ANY);
  const [picked, setPicked] = useState<ReadonlySet<number>>(new Set());
  const [cursor, setCursor] = useState<string | null>(null);
  const today = useToday();
  useEffect(() => {
    if (!list) void readList().catch(() => {});
  }, [list]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: moving the request to another collection also changes the list
  const all = useMemo(
    () => (list ?? []).filter((entry) => !within || isAbout(entry, within)),
    [list, within, nodes],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: as above
  const rows = useMemo(() => arrange(all, wanted), [all, wanted, nodes]);
  if (!list) return <Waiting />;
  if (!all.length) {
    return (
      <div className={styles.page}>
        <Nothing />
      </div>
    );
  }

  // A row filtered out must not be deleted along.
  const chosen = rows.filter(({ id }) => picked.has(id)).map(({ id }) => id);
  const at = rows.findIndex((row) => keyOf(row) === cursor);
  const toggle = (id: number, on = !picked.has(id)) => {
    const next = new Set(picked);
    if (on) next.add(id);
    else next.delete(id);
    setPicked(next);
  };
  const remove = async (ids: number[]) => {
    if (!ids.length || !(await removeRuns(ids))) return;
    setPicked(new Set());
    aimAt(HISTORY);
  };
  const onKey = (key: string, { shiftKey }: { shiftKey: boolean }) => {
    const row = rows[at];
    if (key === 'Enter' && row) {
      showRun(row.id);
      return true;
    }
    if (key === ' ' && row) {
      toggle(row.id);
      return true;
    }
    if ((key === 'Delete' || key === 'Backspace') && (chosen.length || row)) {
      void remove(chosen.length ? chosen : row ? [row.id] : []);
      return true;
    }
    const next = stepTo(rows, at, key);
    if (!next) return false;
    if (shiftKey && row) setPicked(new Set([...picked, row.id, next.id]));
    setCursor(keyOf(next));
    return true;
  };
  const menu = (row: RunEntry): MenuEntry[] => {
    setCursor(keyOf(row));
    const picks = chosen.includes(row.id) ? chosen : [row.id];
    const idle = picks.filter((id) => !active.some((run) => run.id === id));
    return [
      { label: t('Show results'), onSelect: () => showRun(row.id) },
      row.state === 'running'
        ? { label: t('Stop'), onSelect: () => void stopRun(row.id) }
        : { label: t('Export'), items: exportMenu(row) },
      idle.length > 0 && '-',
      idle.length > 0 && {
        label: t('Delete {count} {count:run|runs}', { count: idle.length }),
        icon: Trash2,
        danger: true,
        onSelect: () => void remove(idle),
      },
    ];
  };

  return (
    <div className={styles.page}>
      <Filters wanted={wanted} onChange={setWanted} list={all} withCollection={!within} />
      {rows.length ? (
        <List
          label={t('Runs')}
          many
          rows={rows}
          keyOf={keyOf}
          height={44}
          cursor={cursor}
          aim={HISTORY}
          describe={(entry) => ({
            label: [namedOr(entry.name), stateWords(entry).label, momentOf(entry.at, today)].join(
              ', ',
            ),
            selected: picked.has(entry.id),
            className: picked.has(entry.id) ? styles.picked : undefined,
          })}
          onKey={onKey}
          onPick={(row, { metaKey, shiftKey }) => {
            setCursor(keyOf(row));
            if (metaKey) toggle(row.id);
            else if (shiftKey) {
              const [from, to] = [Math.max(at, 0), rows.indexOf(row)].toSorted((a, b) => a - b);
              setPicked(new Set(rows.slice(from, (to ?? 0) + 1).map(({ id }) => id)));
            } else showRun(row.id);
          }}
          menu={menu}
          className={styles.list}
        >
          {(entry) => (
            <>
              <Checkbox
                label={t('Select run {name}', { name: namedOr(entry.name) })}
                hideLabel
                skipTab
                checked={picked.has(entry.id)}
                onChange={(on) => toggle(entry.id, on)}
              />
              <Entry entry={entry} today={today} inside={within ? null : collectionOf(entry)} />
            </>
          )}
        </List>
      ) : (
        <EmptyState
          icon={SearchX}
          title={t('No matching runs')}
          actions={<Button onClick={() => setWanted(ANY)}>{t('Clear filter')}</Button>}
        />
      )}
      {chosen.length > 0 && (
        <div role="toolbar" aria-label={t('Actions for selected runs')} className={styles.bar}>
          <span className={styles.words}>
            {t('{count} {count:run|runs} selected', { count: chosen.length })}
          </span>
          <Button size="sm" icon={Trash2} onClick={() => void remove(chosen)}>
            {t('Delete')}
          </Button>
          <IconButton
            label={t('Clear selection')}
            icon={X}
            size="sm"
            onClick={() => setPicked(new Set())}
          />
        </div>
      )}
    </div>
  );
}

function Nothing() {
  return (
    <EmptyState
      icon={History}
      title={t('No runs yet')}
      actions={
        <Button icon={FileUp} onClick={() => void importRun()}>
          {t('Open results file…')}
        </Button>
      }
    >
      {t(
        'Results appear here after you run a collection. You can also open results files from this app, Newman and Postman.',
      )}
    </EmptyState>
  );
}
