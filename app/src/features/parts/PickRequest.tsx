import { useId, useMemo, useState } from 'react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { nameOf, pathTo, useTree } from '@/state/tree';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { ItemName } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { SearchField } from '@/ui/TextField';
import styles from './PickRequest.module.css';

/** Beyond this many rows, typing to search beats scrolling. */
const SHOWN = 100;

interface Options {
  title: string;
  description: string;
  submitLabel: string;
  /** The list's name, for screen readers. */
  label: string;
  /** Whether this request can be chosen. */
  accepts?: (node: TreeNode) => boolean;
}

/** Asks the user to pick a saved request. */
export const pickRequest = (options: Options): Promise<string | undefined> =>
  openDialog<string>((close) => <PickRequest {...options} close={close} />);

const anything = () => true;

function PickRequest({
  title,
  description,
  submitLabel,
  label,
  accepts = anything,
  close,
}: Options & { close: (id?: string) => void }) {
  const nodes = useTree((state) => state.nodes);
  const [query, setQuery] = useState('');
  const [chosen, setChosen] = useState<string | null>(null);
  const group = useId();
  const found = useMemo(() => {
    const trail = (id: string) => pathTo(id, nodes).slice(0, -1).map(nameOf).join(' › ');
    const all = Object.values(nodes).filter(
      (one) => one.kind === 'request' && !one.problem && accepts(one),
    );
    if (!query.trim()) return all.slice(0, SHOWN).map((one) => ({ one, trail: trail(one.id) }));
    return all
      .map((one) => ({ one, trail: trail(one.id) }))
      .map((row) => ({ ...row, points: score(query, row.one.name, `${row.trail} ${row.one.url}`) }))
      .filter(({ points }) => points > 0)
      .toSorted((a, b) => b.points - a.points)
      .slice(0, SHOWN);
  }, [nodes, accepts, query]);
  return (
    <Dialog
      title={title}
      description={description}
      size="md"
      submitLabel={submitLabel}
      submitDisabled={!chosen}
      onClose={() => close()}
      onSubmit={() => chosen && close(chosen)}
    >
      <SearchField label={t('Search by name or URL')} value={query} onChange={setQuery} />
      <div role="radiogroup" aria-label={label} className={styles.list}>
        {found.map(({ one, trail }) => (
          <label key={one.id} className={styles.row}>
            <input
              type="radio"
              className="sr-only"
              name={group}
              checked={chosen === one.id}
              onChange={() => setChosen(one.id)}
            />
            <MethodLabel method={one.method ?? 'GET'} short column />
            <span className={styles.name}>
              <ItemName name={one.name} />
            </span>
            <span className={styles.trail}>{trail}</span>
          </label>
        ))}
        {found.length === 0 && <p className={styles.none}>{t('No matching requests')}</p>}
        {found.length === SHOWN && (
          <p className={styles.none}>{t('There are more. Type to search')}</p>
        )}
      </div>
    </Dialog>
  );
}
