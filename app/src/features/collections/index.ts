import { FolderInput, Library, Link, LocateFixed } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { activeItem } from '@/state/tabs';
import { GLOBALS, nodeOf } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import { addCollection } from './actions';
import { CollectionsView } from './CollectionsView';
import { GroupEditor } from './GroupEditor';
import { ItemsHead, useCollectionMatches } from './ItemsHead';
import { copyLink, readLink } from './links';
import { groupSections } from './sections';
import { moveTo } from './transfer/TransferDialog';
import { vietnamese } from './vietnamese';
import { revealItem, setOpen } from './view';

const activeNode = () => nodeOf(activeItem());
// Moving a dataset takes only the YAML file; the data files stay behind, so it breaks in the new place.
const canMove = (node: TreeNode | undefined) =>
  node !== undefined && node.id !== GLOBALS && node.kind !== 'dataset';

/** Offered for every item kind, so environments use it too. */
function moveMenu(nodes: TreeNode[]): MenuEntry[] {
  const ids = nodes.map(({ id }) => id);
  // Collections are top level and folders are not, so they cannot be moved to one place together.
  const isMixed = new Set(nodes.map(({ kind }) => kind === 'collection')).size > 1;
  return [
    nodes.every(canMove) &&
      !isMixed && {
        label: t('Move to…'),
        icon: FolderInput,
        onSelect: () => void moveTo(ids),
      },
  ];
}

/** Stands on its own because the Share button at the top of a request uses it too. */
function shareMenu([first, ...others]: TreeNode[]): MenuEntry[] {
  if (!first || others.length) return [];
  return [{ label: t('Copy link'), icon: Link, onSelect: () => void copyLink(first.id) }];
}

export const collections: Feature = {
  id: 'collections',
  vietnamese,
  sidebar: [
    {
      id: 'collections',
      title: () => t('Collections'),
      icon: Library,
      order: 10,
      place: 'section',
      component: CollectionsView,
      useMatches: useCollectionMatches,
    },
  ],
  sidebarHead: [{ id: 'filter', order: 10, component: ItemsHead }],
  commands: [
    {
      id: 'collection.new',
      title: () => t('New collection'),
      shortcut: 'Mod+Alt+N',
      icon: Library,
      menu: ['file', 110],
      run: () => addCollection(),
    },
    {
      id: 'item.move',
      title: () => t('Move the open item to…'),
      icon: FolderInput,
      enabled: () => canMove(activeNode()),
      menu: ['file', 330],
      run: () => moveTo([activeItem() ?? '']),
    },
    {
      id: 'item.copyLink',
      title: () => t('Copy a link to the open item'),
      icon: Link,
      enabled: () => activeNode() !== undefined,
      menu: ['file', 340],
      run: () => copyLink(activeItem() ?? ''),
    },
    {
      id: 'view.revealInTree',
      title: () => t('Show the open item in the tree'),
      shortcut: 'Mod+Shift+J',
      icon: LocateFixed,
      enabled: () => activeNode() !== undefined,
      menu: ['view', 300],
      run: () => {
        const id = activeItem();
        if (!id) return;
        showArea('sidebar', 'collections');
        revealItem(id);
        // Collections and folders expand, because the user went to them to see inside.
        setOpen([id], true);
      },
    },
  ],
  creators: [
    {
      id: 'collection',
      title: () => 'Collection',
      icon: Library,
      order: 20,
      command: 'collection.new',
      run: () => addCollection(),
    },
  ],
  editors: { collection: GroupEditor, folder: GroupEditor },
  groupSections,
  itemMenus: [
    { id: 'move', order: 89, entries: moveMenu },
    { id: 'share', order: 90, entries: shareMenu },
  ],
  paletteReaders: [{ id: 'link', order: 5, read: readLink }],
};
