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
    title: () => t('Bật tắt thanh bên'),
    shortcut: 'Mod+\\',
    menu: ['view', 200],
    run: () => toggleArea('sidebar'),
  },
  {
    id: 'view.drawer',
    title: () => t('Bật tắt khung dưới'),
    shortcut: 'Mod+J',
    menu: ['view', 210],
    run: () => toggleArea('drawer'),
  },
  {
    id: 'view.sidePanel',
    title: () => t('Bật tắt khung phải'),
    shortcut: 'Mod+Shift+\\',
    enabled: hasSidePanel,
    menu: ['view', 220],
    run: () => toggleArea('sidePanel'),
  },
  {
    id: 'view.layout',
    title: () => t('Đổi chỗ response: bên dưới hoặc bên phải'),
    shortcut: 'Mod+Alt+V',
    menu: ['view', 240],
    run: swapLayout,
  },
  {
    id: 'view.maximizeRequest',
    title: () => t('Phóng to phần soạn request'),
    shortcut: 'Mod+Alt+1',
    enabled: hasItem,
    menu: ['view', 300],
    run: () => togglePane('request'),
  },
  {
    id: 'view.maximizeResponse',
    title: () => t('Phóng to response'),
    shortcut: 'Mod+Alt+2',
    enabled: hasItem,
    menu: ['view', 310],
    run: () => togglePane('response'),
  },
  {
    id: 'view.maximizePane',
    title: () =>
      useTabs.getState().model.maximizedTabsetId
        ? t('Hiện lại các khung khác')
        : t('Phóng to khung tab đang dùng'),
    enabled: () => tabsets(useTabs.getState().model.root).length > 1,
    menu: ['view', 320],
    run: togglePaneSize,
  },
  {
    id: 'view.focus',
    title: () => t('Tập trung: chỉ còn khung đang làm'),
    shortcut: 'Mod+Alt+Z',
    icon: Focus,
    menu: ['view', 330],
    run: toggleFocusMode,
  },
  {
    id: 'view.swapSides',
    title: () => t('Đổi chỗ hai thanh bên'),
    icon: LayoutPanelLeft,
    menu: ['view', 340],
    run: swapSides,
  },
  {
    id: 'view.reset',
    title: () => t('Đặt lại bố cục'),
    menu: ['view', 350],
    run: resetLayout,
  },
  {
    id: 'view.toRequest',
    title: () => t('Tới phần soạn request'),
    enabled: hasItem,
    menu: ['window', 280],
    run: () => goToHalf('request'),
  },
  {
    id: 'view.toResponse',
    title: () => t('Tới response'),
    enabled: hasItem,
    menu: ['window', 290],
    run: () => goToHalf('response'),
  },
  {
    id: 'view.nextRegion',
    title: () => t('Sang vùng kế tiếp'),
    shortcut: 'F6',
    menu: ['window', 300],
    run: () => focusRegion(1),
  },
  {
    id: 'view.previousRegion',
    title: () => t('Về vùng phía trước'),
    shortcut: 'Shift+F6',
    menu: ['window', 310],
    run: () => focusRegion(-1),
  },
  ...sectionCommands('edit', NUMBERED, (number) =>
    t('Mở mục thứ {number} của phần soạn', { number }),
  ),
  ...sectionCommands('answer', `${NUMBERED}+Shift`, (number) =>
    t('Mở mục thứ {number} của response', { number }),
  ),
];
