import { useVirtualizer } from '@tanstack/react-virtual';
import { FileText, RotateCcw } from 'lucide-react';
import { useMemo, useRef } from 'react';
import type { FileChange } from '@/engine/api';
import { ActionMark } from '@/features/parts/changes/ActionMark';
import { describePart } from '@/features/parts/changes/describe';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { useTabs } from '@/state/tabs';
import { IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { discard, openConflicts, openDiff } from './actions';
import styles from './git.module.css';
import { type Group, grouped, pathIn } from './groups';
import { isPicked, useGit } from './state';

type Row = { group: Group } | { change: FileChange };

const flip = (keys: string[]) =>
  useGit.setState(({ toggled }) => {
    const flipped = new Set(toggled);
    for (const key of keys) if (!flipped.delete(key)) flipped.add(key);
    return { toggled: [...flipped] };
  });

/** The name under the item name: the folder holding it, then what changed. */
function detail(change: FileChange): string {
  if (change.action === 'conflict') return t('Changed on both sides, needs your choice');
  if (change.broken) return t('The file is broken, so it cannot be compared by item');
  const parts = change.parts.map(describePart).join(', ');
  return [pathIn(change), parts].filter(Boolean).join(' · ');
}

export function ChangeList({ changes }: { changes: FileChange[] }) {
  const toggled = useGit((state) => state.toggled);
  const busy = useGit((state) => state.busy !== null);
  const open = useTabs(({ active }) => (active?.type === 'gitDiff' ? active.id : null));
  const box = useRef<HTMLDivElement>(null);
  const rows = useMemo(
    (): Row[] =>
      grouped(changes).flatMap((group) => [
        { group },
        ...group.changes.map((change) => ({ change })),
      ]),
    [changes],
  );
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => ('group' in (rows[index] ?? {}) ? 28 : 40),
    overscan: 10,
    getItemKey: (index) => {
      const row = rows[index];
      return !row ? index : 'group' in row ? `group ${row.group.name}` : row.change.key;
    },
  });
  return (
    <div ref={box} className={styles.list}>
      <ul className={styles.rows} style={{ height: list.getTotalSize() }} aria-label={t('Changes')}>
        {list.getVirtualItems().map(({ index, key, start, size }) => {
          const row = rows[index];
          if (!row) return null;
          const style = { transform: `translateY(${start}px)`, height: size };
          if ('group' in row) {
            const { name, changes: inside } = row.group;
            const able = inside.filter(({ action }) => action !== 'conflict');
            const picked = able.filter((change) => isPicked(change, toggled));
            return (
              <li key={key} className={styles.group} style={style}>
                <input
                  type="checkbox"
                  aria-label={t('Select all of {name}', { name })}
                  disabled={!able.length}
                  checked={able.length > 0 && picked.length === able.length}
                  ref={(box) => {
                    if (box) box.indeterminate = picked.length > 0 && picked.length < able.length;
                  }}
                  onChange={() => {
                    const all = picked.length === able.length;
                    const wrong = able.filter((change) => isPicked(change, toggled) === all);
                    flip(wrong.map(({ key }) => key));
                  }}
                />
                <span className={styles.groupName}>{name}</span>
                <span className={styles.count}>{inside.length}</span>
              </li>
            );
          }
          const { change } = row;
          const conflict = change.action === 'conflict';
          const name = namedOr(change.name);
          return (
            <li key={key} className={styles.row} style={style} data-open={open === change.key}>
              <input
                type="checkbox"
                aria-label={t('Include {name} in the commit', { name })}
                disabled={conflict}
                checked={isPicked(change, toggled)}
                onChange={() => flip([change.key])}
              />
              <button
                type="button"
                className={styles.change}
                title={[name, detail(change)].filter(Boolean).join('\n')}
                onClick={() => (conflict ? openConflicts() : openDiff(change.key))}
              >
                <ActionMark action={change.action} />
                {change.kind ? (
                  <ItemIcon
                    node={{
                      id: change.key,
                      kind: change.kind,
                      method: change.method,
                      color: null,
                    }}
                  />
                ) : (
                  <FileText size={14} aria-hidden />
                )}
                <span className={styles.words}>
                  <span className={styles.name}>
                    <ItemName name={change.name} />
                  </span>
                  <span className={styles.detail}>{detail(change)}</span>
                </span>
              </button>
              {change.item && !conflict && (
                <IconButton
                  label={t('Discard changes to {name}', { name })}
                  icon={RotateCcw}
                  size="sm"
                  className={styles.discard}
                  disabled={busy}
                  onClick={() => void discard([change])}
                />
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
