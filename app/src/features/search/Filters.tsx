import { Folder, Library, X } from 'lucide-react';
import { useMemo } from 'react';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Menu, type MenuEntry } from '@/ui/Menu';
import styles from './Fields.module.css';
import { clearFilters, useSearch, want } from './state';

/** Adds to the list if absent, removes if present. */
const flip = <T,>(list: T[], one: T): T[] =>
  list.includes(one) ? list.filter((other) => other !== one) : [...list, one];

export function Filters() {
  const { places, methods, tags, within } = useSearch((state) => state.wanted);
  const nodes = useTree((state) => state.nodes);
  const known = useMemo(() => {
    const all = Object.values(nodes);
    const sorted = (list: (string | null)[]) =>
      [...new Set(list)].filter((one) => one !== null).toSorted((a, b) => a.localeCompare(b));
    return {
      methods: sorted(all.map(({ method }) => method)),
      tags: sorted(all.flatMap((node) => node.tags)),
    };
  }, [nodes]);
  const kinds = contributions('searchPlaces');
  const titles = kinds.filter(({ id }) => places.includes(id)).map(({ title }) => title());
  const entries = (list: string[], chosen: string[], change: (next: string[]) => void) =>
    list.map((one) => ({
      label: one,
      checked: chosen.includes(one),
      stay: true,
      onSelect: () => change(flip(chosen, one)),
    }));
  const any = places.length + methods.length + tags.length > 0 || within !== null;
  return (
    <div className={styles.filters}>
      <Filter
        name={t('Place')}
        chosen={titles}
        entries={kinds.map(({ id, title }) => ({
          label: title(),
          checked: places.includes(id),
          stay: true,
          onSelect: () => want({ places: flip(places, id) }),
        }))}
      />
      <Filter
        name="Method"
        chosen={methods}
        entries={entries(known.methods, methods, (next) => want({ methods: next }))}
      />
      <Filter
        name={t('Tags')}
        chosen={tags}
        entries={entries(known.tags, tags, (next) => want({ tags: next }))}
      />
      {any && (
        <Button size="sm" variant="ghost" onClick={clearFilters}>
          {t('Clear filter')}
        </Button>
      )}
    </div>
  );
}

function Filter({
  name,
  chosen,
  entries,
}: {
  name: string;
  chosen: string[];
  entries: MenuEntry[];
}) {
  if (!entries.length) return null;
  const value = chosen.length > 1 ? `${chosen[0]} +${chosen.length - 1}` : chosen[0];
  return (
    <Menu items={entries}>
      <Button size="sm" className={value ? styles.chosen : undefined}>
        {value ? `${name}: ${value}` : name}
      </Button>
    </Menu>
  );
}

/** Where it is searching, always shown so the user does not forget they are searching only a part. */
export function Within() {
  const within = useSearch((state) => state.wanted.within);
  const node = useTree(({ nodes }) => (within ? nodes[within] : undefined));
  if (!within) return null;
  const Icon = node?.kind === 'collection' ? Library : Folder;
  const name = node ? namedOr(node.name) : t('a deleted place');
  return (
    <div className={styles.within}>
      <Icon size={13} aria-hidden />
      <span title={name}>{t('Only in {name}', { name })}</span>
      <IconButton
        label={t('Search the whole workspace')}
        icon={X}
        size="sm"
        onClick={() => want({ within: null })}
      />
    </div>
  );
}
