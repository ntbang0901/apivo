import {
  ChevronsDownUp,
  ChevronsUpDown,
  ClipboardPaste,
  FolderDown,
  LayoutTemplate,
  MoreHorizontal,
  Plus,
  Trash2,
} from 'lucide-react';
import { useMemo } from 'react';
import { t } from '@/i18n';
import { barMenu } from '@/shell/bars';
import { creatorSearch, groupedCreators } from '@/shell/creators';
import { runCommand } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import { isItem, useTree } from '@/state/tree';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { canPaste, paste } from './clipboard';
import { FilterBar } from './FilterBar';
import { matcher, NO_FILTER } from './filter';
import styles from './ItemsHead.module.css';
import { type CollectionOrder, closeEverything, openEverything, useCollectionOrder } from './view';

/**
 * The number of requests matching the filter, shown in the Collections heading while the section is
 * collapsed.
 */
export function useCollectionMatches(query: string): number {
  const nodes = useTree((state) => state.nodes);
  return useMemo(() => {
    if (!query.trim()) return 0;
    const match = matcher({ filter: { ...NO_FILTER, query }, unsaved: new Set() });
    return Object.values(nodes).filter(
      (node) => isItem(node.kind) && match.item(node, match.top).shown,
    ).length;
  }, [nodes, query]);
}

/** The top row of the Items tab: the shared filter box, then new, import and other tree actions. */
export function ItemsHead() {
  const [order, setOrder] = useCollectionOrder();
  const view = (value: CollectionOrder, label: string): MenuEntry => ({
    label,
    checked: order === value,
    onSelect: () => setOrder(value),
  });
  const shortcut = useShortcut('app.new');
  const more = (): MenuEntry[] => [
    {
      label: t('Create from a template…'),
      icon: LayoutTemplate,
      onSelect: () => runCommand('template.use'),
    },
    '-',
    { label: t('Expand all'), icon: ChevronsUpDown, onSelect: openEverything },
    { label: t('Collapse all'), icon: ChevronsDownUp, onSelect: closeEverything },
    canPaste(null) && '-',
    canPaste(null) && { label: t('Paste'), icon: ClipboardPaste, onSelect: () => void paste(null) },
    '-',
    { heading: t('Collection order') },
    view('manual', t('Manual')),
    view('name', t('By name')),
    view('recent', t('Recently used first')),
    '-',
    { label: t('Show and hide sections'), items: barMenu('rail') },
    { label: t('Trash'), icon: Trash2, onSelect: () => runCommand('trash.open') },
  ];
  return (
    <div className={styles.head}>
      <FilterBar />
      <Menu items={groupedCreators} search={creatorSearch()}>
        <IconButton label={t('Create')} icon={Plus} size="sm" shortcut={shortcut} data-new />
      </Menu>
      <IconButton
        label={t('Import data')}
        icon={FolderDown}
        size="sm"
        onClick={() => runCommand('import.open')}
      />
      <Menu align="end" items={more}>
        <IconButton label={t('More actions for the tree')} icon={MoreHorizontal} size="sm" />
      </Menu>
    </div>
  );
}
