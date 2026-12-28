import { ArrowLeft, ArrowRight, Pin, Search, SquareStack } from 'lucide-react';
import { t } from '@/i18n';
import { selectAt, selectNeighbour } from '@/state/panes';
import { reopenClosedTab, useTabs } from '@/state/tabs';
import { canStep, stepVisit } from '@/state/visits';
import type { Command } from './registry';
import { onMac } from './shortcuts';
import { openTabSearch } from './TabSearch';
import { stepRecent } from './TabSwitcher';
import {
  closableTabs,
  isItemTab,
  onActive,
  othersOf,
  rightOf,
  savedTabs,
  tabWork,
} from './tabActions';

const active = () => useTabs.getState().active;
const hasTab = () => active() !== null;
const hasSome = (find: (tab: NonNullable<ReturnType<typeof active>>) => unknown[]) => () => {
  const tab = active();
  return tab !== null && find(tab).length > 0;
};
/** Ngoài macOS thì phím Ctrl chính là phím chính của app. */
const CTRL = onMac ? 'Ctrl' : 'Mod';

const numbered = Array.from({ length: 9 }, (_, index): Command => {
  const last = index === 8;
  return {
    id: `tab.${index + 1}`,
    title: () => (last ? t('Go to last tab') : t('Go to tab {number}', { number: index + 1 })),
    shortcut: `Mod+${index + 1}`,
    hidden: true,
    run: () => selectAt(last ? -1 : index),
  };
});

export const tabCommands: Command[] = [
  {
    id: 'tab.close',
    title: () => t('Close tab'),
    shortcut: 'Mod+W',
    enabled: hasTab,
    menu: ['file', 400],
    run: onActive(tabWork.close),
  },
  {
    id: 'tab.closeNow',
    title: () => t('Close tab without asking'),
    shortcut: 'Mod+Alt+W',
    enabled: hasTab,
    run: onActive(tabWork.closeNow),
  },
  {
    id: 'tab.closeOthers',
    title: () => t('Close other tabs'),
    enabled: hasSome(othersOf),
    run: onActive(tabWork.closeOthers),
  },
  {
    id: 'tab.closeRight',
    title: () => t('Close tabs to the right'),
    enabled: hasSome(rightOf),
    run: onActive(tabWork.closeRight),
  },
  {
    id: 'tab.closeSaved',
    title: () => t('Close saved tabs'),
    enabled: () => savedTabs().length > 0,
    run: tabWork.closeSaved,
  },
  {
    id: 'tab.closeAll',
    title: () => t('Close all tabs'),
    enabled: () => closableTabs().length > 0,
    menu: ['file', 410],
    run: tabWork.closeAll,
  },
  {
    id: 'tab.reopen',
    title: () => t('Reopen closed tab'),
    shortcut: 'Mod+Shift+T',
    menu: ['file', 420],
    run: () => reopenClosedTab(),
  },
  {
    id: 'tab.duplicate',
    title: () => t('Duplicate tab'),
    icon: SquareStack,
    enabled: () => {
      const tab = active();
      return tab !== null && isItemTab(tab);
    },
    menu: ['file', 330],
    run: onActive(tabWork.duplicate),
  },
  {
    id: 'tab.pin',
    title: () => (active()?.pinned ? t('Unpin tab') : t('Pin tab')),
    icon: Pin,
    enabled: hasTab,
    menu: ['window', 130],
    run: onActive(tabWork.pin),
  },
  {
    id: 'tab.search',
    title: () => t('Search tabs'),
    shortcut: 'Mod+Shift+A',
    icon: Search,
    menu: ['window', 90],
    run: openTabSearch,
  },
  {
    id: 'tab.back',
    title: () => t('Go back to the previous tab'),
    shortcut: 'Mod+Alt+Left',
    icon: ArrowLeft,
    enabled: () => canStep(-1),
    menu: ['window', 92],
    run: () => stepVisit(-1),
  },
  {
    id: 'tab.forward',
    title: () => t('Go forward again'),
    shortcut: 'Mod+Alt+Right',
    icon: ArrowRight,
    enabled: () => canStep(1),
    menu: ['window', 94],
    run: () => stepVisit(1),
  },
  {
    id: 'tab.recent',
    title: () => t('Go to the last tab'),
    shortcut: `${CTRL}+Tab`,
    hidden: true,
    run: () => stepRecent(1),
  },
  {
    id: 'tab.recentBack',
    title: () => t('Step back through recent tabs'),
    shortcut: `${CTRL}+Shift+Tab`,
    hidden: true,
    run: () => stepRecent(-1),
  },
  {
    id: 'tab.next',
    title: () => t('Next tab'),
    shortcut: 'Mod+Shift+]',
    menu: ['window', 100],
    run: () => selectNeighbour(1),
  },
  {
    id: 'tab.previous',
    title: () => t('Previous tab'),
    shortcut: 'Mod+Shift+[',
    menu: ['window', 110],
    run: () => selectNeighbour(-1),
  },
  {
    id: 'tab.splitRight',
    title: () => t('Split tab right'),
    shortcut: 'Mod+Alt+\\',
    enabled: hasTab,
    menu: ['window', 200],
    run: onActive(tabWork.splitRight),
  },
  {
    id: 'tab.splitDown',
    title: () => t('Split tab down'),
    enabled: hasTab,
    menu: ['window', 210],
    run: onActive(tabWork.splitDown),
  },
  ...numbered,
];
