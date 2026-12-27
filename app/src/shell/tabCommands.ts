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
    title: () => (last ? t('Tới tab cuối') : t('Tới tab thứ {number}', { number: index + 1 })),
    shortcut: `Mod+${index + 1}`,
    hidden: true,
    run: () => selectAt(last ? -1 : index),
  };
});

export const tabCommands: Command[] = [
  {
    id: 'tab.close',
    title: () => t('Đóng tab'),
    shortcut: 'Mod+W',
    enabled: hasTab,
    menu: ['file', 400],
    run: onActive(tabWork.close),
  },
  {
    id: 'tab.closeNow',
    title: () => t('Đóng tab, không hỏi'),
    shortcut: 'Mod+Alt+W',
    enabled: hasTab,
    run: onActive(tabWork.closeNow),
  },
  {
    id: 'tab.closeOthers',
    title: () => t('Đóng các tab khác'),
    enabled: hasSome(othersOf),
    run: onActive(tabWork.closeOthers),
  },
  {
    id: 'tab.closeRight',
    title: () => t('Đóng các tab bên phải'),
    enabled: hasSome(rightOf),
    run: onActive(tabWork.closeRight),
  },
  {
    id: 'tab.closeSaved',
    title: () => t('Đóng các tab đã lưu'),
    enabled: () => savedTabs().length > 0,
    run: tabWork.closeSaved,
  },
  {
    id: 'tab.closeAll',
    title: () => t('Đóng tất cả tab'),
    enabled: () => closableTabs().length > 0,
    menu: ['file', 410],
    run: tabWork.closeAll,
  },
  {
    id: 'tab.reopen',
    title: () => t('Mở lại tab vừa đóng'),
    shortcut: 'Mod+Shift+T',
    menu: ['file', 420],
    run: () => reopenClosedTab(),
  },
  {
    id: 'tab.duplicate',
    title: () => t('Nhân đôi tab'),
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
    title: () => (active()?.pinned ? t('Bỏ ghim tab') : t('Ghim tab')),
    icon: Pin,
    enabled: hasTab,
    menu: ['window', 130],
    run: onActive(tabWork.pin),
  },
  {
    id: 'tab.search',
    title: () => t('Tìm trong các tab'),
    shortcut: 'Mod+Shift+A',
    icon: Search,
    menu: ['window', 90],
    run: openTabSearch,
  },
  {
    id: 'tab.back',
    title: () => t('Lui về tab đã xem trước đó'),
    shortcut: 'Mod+Alt+Left',
    icon: ArrowLeft,
    enabled: () => canStep(-1),
    menu: ['window', 92],
    run: () => stepVisit(-1),
  },
  {
    id: 'tab.forward',
    title: () => t('Tới tab vừa lui khỏi'),
    shortcut: 'Mod+Alt+Right',
    icon: ArrowRight,
    enabled: () => canStep(1),
    menu: ['window', 94],
    run: () => stepVisit(1),
  },
  {
    id: 'tab.recent',
    title: () => t('Về tab vừa xem'),
    shortcut: `${CTRL}+Tab`,
    hidden: true,
    run: () => stepRecent(1),
  },
  {
    id: 'tab.recentBack',
    title: () => t('Lùi trong danh sách tab vừa xem'),
    shortcut: `${CTRL}+Shift+Tab`,
    hidden: true,
    run: () => stepRecent(-1),
  },
  {
    id: 'tab.next',
    title: () => t('Tab kế tiếp'),
    shortcut: 'Mod+Shift+]',
    menu: ['window', 100],
    run: () => selectNeighbour(1),
  },
  {
    id: 'tab.previous',
    title: () => t('Tab phía trước'),
    shortcut: 'Mod+Shift+[',
    menu: ['window', 110],
    run: () => selectNeighbour(-1),
  },
  {
    id: 'tab.splitRight',
    title: () => t('Tách tab sang phải'),
    shortcut: 'Mod+Alt+\\',
    enabled: hasTab,
    menu: ['window', 200],
    run: onActive(tabWork.splitRight),
  },
  {
    id: 'tab.splitDown',
    title: () => t('Tách tab xuống dưới'),
    enabled: hasTab,
    menu: ['window', 210],
    run: onActive(tabWork.splitDown),
  },
  ...numbered,
];
