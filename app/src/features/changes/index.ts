import { Activity, FileClock } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { showArea, toggleView } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { activeItem, openItem, openTab } from '@/state/tabs';
import { GLOBALS } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import { ActivityLabel, ActivityTab } from './ActivityTab';
import { HistoryPanel } from './HistoryPanel';
import { watchChanges } from './state';
import { vietnamese } from './vietnamese';

watchChanges();

const PANEL = 'changes';

function showHistoryOf(id: string): void {
  openItem(id);
  showArea('sidePanel', PANEL);
}

function entries(nodes: TreeNode[]): MenuEntry[] {
  const [first] = nodes;
  return [
    nodes.length === 1 &&
      first &&
      first.id !== GLOBALS && {
        label: t('Change history'),
        icon: FileClock,
        onSelect: () => showHistoryOf(first.id),
      },
  ];
}

export const changes: Feature = {
  id: 'changes',
  vietnamese,
  sidePanels: [
    {
      id: PANEL,
      title: () => t('Change history'),
      icon: FileClock,
      order: 5,
      accepts: (tab) => tab?.type === 'item',
      component: HistoryPanel,
    },
  ],
  tabs: [
    {
      type: 'activity',
      component: ActivityTab,
      label: ActivityLabel,
      name: () => t('Activity'),
    },
  ],
  itemMenus: [{ id: 'changes', order: 95, entries }],
  commands: [
    {
      id: 'changes.panel',
      title: () => t('Show the change history of the open item'),
      icon: FileClock,
      enabled: () => activeItem() !== null,
      menu: ['view', 237],
      run: () => toggleView('sidePanel', PANEL),
    },
    {
      id: 'changes.activity',
      title: () => t('Show workspace activity'),
      icon: Activity,
      menu: ['view', 340],
      run: () => openTab({ type: 'activity', id: 'activity' }),
    },
  ],
};
