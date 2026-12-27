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
import { english } from './english';
import { GroupEditor } from './GroupEditor';
import { ItemsHead, useCollectionMatches } from './ItemsHead';
import { copyLink, readLink } from './links';
import { groupSections } from './sections';
import { moveTo } from './transfer/TransferDialog';
import { revealItem, setOpen } from './view';

const activeNode = () => nodeOf(activeItem());
// Chuyển dataset thì chỉ file YAML đi, file dữ liệu ở lại, nên sang nơi mới nó hỏng.
const canMove = (node: TreeNode | undefined) =>
  node !== undefined && node.id !== GLOBALS && node.kind !== 'dataset';

/** Có cho mọi loại phần tử, nên cả môi trường cũng dùng. */
function moveMenu(nodes: TreeNode[]): MenuEntry[] {
  const ids = nodes.map(({ id }) => id);
  // Collection đứng ngoài cùng còn folder thì không, nên không chuyển chung một chỗ được.
  const isMixed = new Set(nodes.map(({ kind }) => kind === 'collection')).size > 1;
  return [
    nodes.every(canMove) &&
      !isMixed && {
        label: t('Chuyển tới…'),
        icon: FolderInput,
        onSelect: () => void moveTo(ids),
      },
  ];
}

/** Đứng riêng vì nút Chia sẻ ở đầu request cũng dùng. */
function shareMenu([first, ...others]: TreeNode[]): MenuEntry[] {
  if (!first || others.length) return [];
  return [{ label: t('Sao chép link'), icon: Link, onSelect: () => void copyLink(first.id) }];
}

export const collections: Feature = {
  id: 'collections',
  english,
  sidebar: [
    {
      id: 'collections',
      title: () => 'Collections',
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
      title: () => t('Collection mới'),
      shortcut: 'Mod+Alt+N',
      icon: Library,
      menu: ['file', 110],
      run: () => addCollection(),
    },
    {
      id: 'item.move',
      title: () => t('Chuyển phần tử đang mở tới…'),
      icon: FolderInput,
      enabled: () => canMove(activeNode()),
      menu: ['file', 330],
      run: () => moveTo([activeItem() ?? '']),
    },
    {
      id: 'item.copyLink',
      title: () => t('Sao chép link tới phần tử đang mở'),
      icon: Link,
      enabled: () => activeNode() !== undefined,
      menu: ['file', 340],
      run: () => copyLink(activeItem() ?? ''),
    },
    {
      id: 'view.revealInTree',
      title: () => t('Hiện phần tử đang mở trong cây'),
      shortcut: 'Mod+Shift+J',
      icon: LocateFixed,
      enabled: () => activeNode() !== undefined,
      menu: ['view', 300],
      run: () => {
        const id = activeItem();
        if (!id) return;
        showArea('sidebar', 'collections');
        revealItem(id);
        // Collection hay folder thì mở ra luôn, vì người dùng tìm tới nó để xem bên trong.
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
