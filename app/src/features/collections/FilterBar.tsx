import { ListFilter } from 'lucide-react';
import { useMemo } from 'react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { useDrafts } from '@/state/drafts';
import { useMemory } from '@/state/memory';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { SearchField } from '@/ui/TextField';
import styles from './FilterBar.module.css';
import { countChosen, methodOf, NO_FILTER } from './filter';
import { byName, setFilter, useTreeView } from './view';

/** The tree's filter box, with common conditions one click away. */
export function FilterBar() {
  const filter = useTreeView((state) => state.filter);
  const [isWide, setWide] = useMemory('tree filters', false);
  const chosen = countChosen(filter);
  return (
    <div className={styles.bar}>
      <SearchField
        label={t('Filter by name, URL, method, tag')}
        placeholder={t('Filter')}
        value={filter.query}
        onChange={(query) => setFilter({ query })}
        lead={
          <IconButton
            label={chosen ? t('Filters, {count} active', { count: chosen }) : t('Filters')}
            icon={ListFilter}
            size="sm"
            className={styles.conditionsToggle}
            active={isWide || chosen > 0}
            aria-expanded={isWide}
            onClick={() => setWide(!isWide)}
          />
        }
      />
      {isWide && <Conditions />}
      {!isWide && chosen > 0 && (
        <div className={styles.hidden}>
          {t('Filtering by {count} {count:condition|conditions}', { count: chosen })}
          <Clear />
        </div>
      )}
    </div>
  );
}

const Clear = () => (
  <Button
    size="sm"
    variant="ghost"
    onClick={() => setFilter({ ...NO_FILTER, query: useTreeView.getState().filter.query })}
  >
    {t('Clear filter')}
  </Button>
);

function Conditions() {
  const nodes = useTree((state) => state.nodes);
  const drafts = useDrafts();
  const filter = useTreeView((state) => state.filter);
  const { methods, tags, unsaved, starred } = filter;
  const known = useMemo(() => facetsOf([...Object.values(nodes), ...drafts]), [nodes, drafts]);
  // A selected condition no item carries any more still has to show, so it can be unselected.
  const all = (list: string[], picked: string[]) => [
    ...list,
    ...picked.filter((one) => !list.includes(one)),
  ];
  const toggle = (list: string[], one: string) =>
    list.includes(one) ? list.filter((other) => other !== one) : [...list, one];
  return (
    <fieldset className={styles.conditions}>
      <legend className="sr-only">{t('Filters')}</legend>
      <Chip on={unsaved} onToggle={() => setFilter({ unsaved: !unsaved })}>
        {t('Unsaved')}
      </Chip>
      <Chip on={starred} onToggle={() => setFilter({ starred: !starred })}>
        {t('Starred')}
      </Chip>
      {all(known.methods, methods).map((method) => (
        <Chip
          key={method}
          on={methods.includes(method)}
          onToggle={() => setFilter({ methods: toggle(methods, method) })}
        >
          {method}
        </Chip>
      ))}
      {all(known.tags, tags).map((tag) => (
        <Chip
          key={`#${tag}`}
          on={tags.includes(tag)}
          onToggle={() => setFilter({ tags: toggle(tags, tag) })}
        >
          #{tag}
        </Chip>
      ))}
      {countChosen(filter) > 0 && <Clear />}
    </fieldset>
  );
}

function facetsOf(nodes: TreeNode[]): { methods: string[]; tags: string[] } {
  const methods = new Set<string>();
  const tags = new Set<string>();
  for (const node of nodes) {
    const method = methodOf(node);
    if (method) methods.add(method);
    for (const tag of node.tags) tags.add(tag);
  }
  return { methods: [...methods].toSorted(), tags: [...tags].toSorted(byName) };
}

interface ChipProps {
  on: boolean;
  onToggle: () => void;
  children: React.ReactNode;
}

const Chip = ({ on, onToggle, children }: ChipProps) => (
  <button type="button" aria-pressed={on} className={styles.chip} onClick={onToggle}>
    {children}
  </button>
);
