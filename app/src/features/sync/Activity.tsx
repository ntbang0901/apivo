import { FileClock } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import type { LinkState, LogEntry, TrashItem } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { formatDate, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { showArea } from '@/shell/areas';
import { runCommand } from '@/shell/registry';
import { onEngine } from '@/state/events';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Entry, Section, useListed } from './parts';
import styles from './sync.module.css';

function lineOf({ what, name }: LogEntry): string {
  const named = { name: namedOr(name) };
  const count = Number(name);
  const lines: Record<string, () => string> = {
    added: () => t('Received {name}', named),
    updated: () => t('{name} was changed', named),
    moved: () => t('{name} moved', named),
    removed: () => t('{name} was deleted', named),
    unseen: () => t('You no longer have access to {name}', named),
    restored: () => t('Restored {name}', named),
    sent: () => t('Sent {count} {count:change|changes}', { count }),
    revived: () =>
      t('Restored {count} {count:item|items} still in use on another machine', { count }),
    placeLost: () => t('{count} {count:move|moves} replaced by the server version', { count }),
  };
  return lines[what]?.() ?? name;
}

interface Removed {
  /** What sync put in the trash. */
  trash: TrashItem[];
  /** Monitors and shared files can still be recovered: they are not in the trash. */
  beside: string[];
  read: () => void;
}

const isBeside = (kind: string) => kind === 'monitor' || kind === 'file';

function useRemoved(state: LinkState): Removed {
  const [trash, setTrash] = useState<TrashItem[]>([]);
  const [beside, setBeside] = useState<string[]>([]);
  const read = useCallback(() => {
    call('trash.list')
      .then((found) => setTrash(found.filter(({ reason }) => reason !== null)))
      .catch(() => {});
    call('sync.removedBeside', {})
      .then(setBeside)
      .catch(() => {});
  }, []);
  const { syncedAt } = state;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `syncedAt` is only there to know when to read again
  useEffect(() => {
    read();
    const stop = [onEngine('trashChanged', read), onEngine('monitorsChanged', read)];
    return () => {
      for (const one of stop) one();
    };
  }, [read, syncedAt]);
  return { trash, beside, read };
}

/** How to get back what another machine deleted, while still possible. */
function bringBack(entry: LogEntry, removed: Removed): (() => Promise<unknown>) | null {
  const { item, kind, name } = entry;
  if (isBeside(kind)) {
    if (!removed.beside.includes(item)) return null;
    return kind === 'monitor'
      ? () => call('monitor.restore', { id: item })
      : () => call('sync.restoreFile', { path: name });
  }
  const thrown = removed.trash.find((one) => one.item === item);
  return thrown ? () => call('trash.restore', { id: thrown.id }) : null;
}

/** The reverse action of a row, when there is one. */
function Reverse({ entry, removed }: { entry: LogEntry; removed: Removed }) {
  const { what, item } = entry;
  const name = namedOr(entry.name);
  const back = what === 'removed' || what === 'unseen' ? bringBack(entry, removed) : null;
  if (back) {
    const restore = async () => {
      await attempt(t("Couldn't bring it back"), back);
      removed.read();
    };
    return (
      <Button
        size="sm"
        variant="ghost"
        aria-label={t('Bring back {name}', { name })}
        onClick={() => void restore()}
      >
        {t('Bring back')}
      </Button>
    );
  }
  if ((what !== 'updated' && what !== 'moved') || !nodeOf(item)) return null;
  return (
    <IconButton
      size="sm"
      icon={FileClock}
      label={t('See the change history of {name}', { name })}
      onClick={() => {
        openItem(item);
        showArea('sidePanel', 'changes');
      }}
    />
  );
}

const readLog = () => call('sync.log', {});

export function Activity({ state }: { state: LinkState }) {
  const list = useListed<LogEntry>(state, readLog);
  const removed = useRemoved(state);
  if (!list.length) return null;
  const hasTrash = list.some(
    ({ what, kind }) => (what === 'removed' || what === 'unseen') && !isBeside(kind),
  );
  const shown = list.slice(0, 40);
  // Each item has only one button, on its newest row.
  const latest = new Set(
    shown.filter((entry, at) => shown.findIndex(({ item }) => item === entry.item) === at),
  );
  return (
    <Section title={t('Activity')}>
      <ul className={styles.list}>
        {shown.map((entry) => (
          <li
            key={entry.id}
            className={styles.line}
            title={formatDate(entry.at, { dateStyle: 'medium', timeStyle: 'short' })}
          >
            <Entry
              item={entry.item}
              title={lineOf(entry)}
              detail={[entry.by, formatAgo(entry.at)].filter(Boolean).join(' · ')}
            />
            {latest.has(entry) && <Reverse entry={entry} removed={removed} />}
          </li>
        ))}
      </ul>
      {hasTrash && (
        <Button
          size="sm"
          variant="ghost"
          className={styles.more}
          onClick={() => runCommand('trash.open')}
        >
          {t('View deleted items in Trash')}
        </Button>
      )}
    </Section>
  );
}
