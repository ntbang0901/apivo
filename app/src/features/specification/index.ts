import { GitCompareArrows, Link2 } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { useDocs } from '@/state/docs';
import { collectionOf } from '@/state/pins';
import { activeItem } from '@/state/tabs';
import type { MenuEntry } from '@/ui/Menu';
import { openCompare, openLink, recordOf } from './actions';
import { ChangedBanner } from './Banner';
import { SpecSection } from './SpecSection';
import { vietnamese } from './vietnamese';

function specMenu([node, ...others]: TreeNode[]): MenuEntry[] {
  if (node?.kind !== 'collection' || others.length) return [];
  return [
    {
      label: t('Compare with specification…'),
      icon: GitCompareArrows,
      onSelect: () => void openCompare(node.id),
    },
    { label: t('Link to specification…'), icon: Link2, onSelect: () => void openLink(node.id) },
  ];
}

const openCollection = () => collectionOf(activeItem() ?? '');

export const specification: Feature = {
  id: 'specification',
  vietnamese,
  commands: [
    {
      id: 'spec.compare',
      title: () => t('Compare the open collection with its specification…'),
      icon: GitCompareArrows,
      enabled: () => openCollection() !== null,
      run: () => openCompare(openCollection() ?? ''),
    },
    {
      id: 'spec.link',
      title: () => t('Link the open collection to a specification…'),
      icon: Link2,
      enabled: () => openCollection() !== null,
      run: () => openLink(openCollection() ?? ''),
    },
  ],
  itemMenus: [{ id: 'specification', order: 84, entries: specMenu }],
  editorNotices: [{ id: 'specification', order: 40, component: ChangedBanner }],
  groupSections: [
    {
      id: 'specification',
      title: () => t('Specification'),
      order: 80,
      component: SpecSection,
      accepts: (kind) => kind === 'collection',
      useShown: (id) => useDocs((state) => Boolean(recordOf(state.docs[id]?.doc)?.source)),
    },
  ],
};
