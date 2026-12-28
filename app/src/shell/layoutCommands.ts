import { Focus, LayoutPanelLeft } from 'lucide-react';
import { t } from '@/i18n';
import { togglePaneSize } from '@/state/panes';
import { hasSectionAt, openSectionAt, type SectionRow } from '@/state/sectionJump';
import { changeSettings, useSettings } from '@/state/settings';
import { activeItem, tabsets, useTabs } from '@/state/tabs';
import { hasSidePanel, toggleArea } from './areas';
import { resetLayout, showPane, swapSides, toggleFocusMode, togglePane } from './layout';
import { focusHalf, focusRegion } from './regions';
import type { Command } from './registry';
import { onMac } from './shortcuts';

const hasItem = () => activeItem() !== null;

function swapLayout(): void {
  const { requestLayout } = useSettings.getState();
  changeSettings({ requestLayout: requestLayout === 'columns' ? 'rows' : 'columns' });
}

/** Trên macOS, Option cùng một phím số là để gõ ký hiệu. */
const NUMBERED = onMac ? 'Ctrl' : 'Alt';

const sectionCommands = (row: SectionRow, keys: string, title: (number: number) => string) =>
  Array.from(
    { length: 9 },
    (_, index): Command => ({
      id: `section.${row}.${index + 1}`,
      title: () => title(index + 1),
      shortcut: `${keys}+${index + 1}`,
      hidden: true,
      enabled: () => hasSectionAt(row, activeItem(), index),
      run: () => openSectionAt(row, activeItem(), index),
    }),
  );

function goToHalf(half: 'request' | 'response'): void {
  // Nửa đang bị cất thì chưa có trên trang, phải hiện ra rồi mới đưa con trỏ tới được.
  showPane('both');
  requestAnimationFrame(() => focusHalf(half));
}

export const layoutCommands: Command[] = [
  {
    id: 'view.sidebar',
    title: () => t('Toggle sidebar'),
    shortcut: 'Mod+\\',
    menu: ['view', 200],
    run: () => toggleArea('sidebar'),
  },
  {
    id: 'view.drawer',
    title: () => t('Toggle bottom panel'),
    shortcut: 'Mod+J',
    menu: ['view', 210],
    run: () => toggleArea('drawer'),
  },
  {
    id: 'view.sidePanel',
    title: () => t('Toggle right panel'),
    shortcut: 'Mod+Shift+\\',
    enabled: hasSidePanel,
    menu: ['view', 220],
    run: () => toggleArea('sidePanel'),
  },
  {
    id: 'view.layout',
    title: () => t('Move response: below or to the right'),
    shortcut: 'Mod+Alt+V',
    menu: ['view', 240],
    run: swapLayout,
  },
  {
    id: 'view.maximizeRequest',
    title: () => t('Maximize request'),
    shortcut: 'Mod+Alt+1',
    enabled: hasItem,
    menu: ['view', 300],
    run: () => togglePane('request'),
  },
  {
    id: 'view.maximizeResponse',
    title: () => t('Maximize response'),
    shortcut: 'Mod+Alt+2',
    enabled: hasItem,
    menu: ['view', 310],
    run: () => togglePane('response'),
  },
  {
    id: 'view.maximizePane',
    title: () =>
      useTabs.getState().model.maximizedTabsetId
        ? t('Show the other panes')
        : t('Maximize the current pane'),
    enabled: () => tabsets(useTabs.getState().model.root).length > 1,
    menu: ['view', 320],
    run: togglePaneSize,
  },
  {
    id: 'view.focus',
    title: () => t('Focus mode: only the pane you work in'),
    shortcut: 'Mod+Alt+Z',
    icon: Focus,
    menu: ['view', 330],
    run: toggleFocusMode,
  },
  {
    id: 'view.swapSides',
    title: () => t('Swap sidebars'),
    icon: LayoutPanelLeft,
    menu: ['view', 340],
    run: swapSides,
  },
  {
    id: 'view.reset',
    title: () => t('Reset layout'),
    menu: ['view', 350],
    run: resetLayout,
  },
  {
    id: 'view.toRequest',
    title: () => t('Go to request'),
    enabled: hasItem,
    menu: ['window', 280],
    run: () => goToHalf('request'),
  },
  {
    id: 'view.toResponse',
    title: () => t('Go to response'),
    enabled: hasItem,
    menu: ['window', 290],
    run: () => goToHalf('response'),
  },
  {
    id: 'view.nextRegion',
    title: () => t('Go to the next region'),
    shortcut: 'F6',
    menu: ['window', 300],
    run: () => focusRegion(1),
  },
  {
    id: 'view.previousRegion',
    title: () => t('Go to the previous region'),
    shortcut: 'Shift+F6',
    menu: ['window', 310],
    run: () => focusRegion(-1),
  },
  ...sectionCommands('edit', NUMBERED, (number) => t('Go to request section {number}', { number })),
  ...sectionCommands('answer', `${NUMBERED}+Shift`, (number) =>
    t('Go to response section {number}', { number }),
  ),
];
