import { Library, LocateFixed } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { activeItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { addCollection } from './actions';
import { CollectionsView } from './CollectionsView';
import { english } from './english';
import { GroupEditor } from './GroupEditor';
import { groupSections } from './sections';
import { revealItem, setOpen } from './view';

export const collections: Feature = {
  id: 'collections',
  english,
  sidebar: [
    {
      id: 'collections',
      title: () => 'Collections',
      icon: Library,
      order: 10,
      component: CollectionsView,
    },
  ],
  commands: [
    {
      id: 'collection.new',
      title: () => t('Collection mới'),
      icon: Library,
      menu: ['file', 110],
      run: () => addCollection(),
    },
    {
      id: 'view.revealInTree',
      title: () => t('Hiện phần tử đang mở trong cây'),
      icon: LocateFixed,
      enabled: () => nodeOf(activeItem()) !== undefined,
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
};
