import { Focus, LayoutPanelLeft } from 'lucide-react';
import { t } from '@/i18n';
import { togglePaneSize } from '@/state/panes';
import { changeSettings, useSettings } from '@/state/settings';
import { activeItem, tabsets, useTabs } from '@/state/tabs';
import { hasSidePanel, toggleArea } from './areas';
import { resetLayout, swapSides, toggleFocusMode, togglePane } from './layout';
import { focusRegion } from './regions';
import type { Command } from './registry';

const hasItem = () => activeItem() !== null;

function swapLayout(): void {
  const { requestLayout } = useSettings.getState();
  changeSettings({ requestLayout: requestLayout === 'columns' ? 'rows' : 'columns' });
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
];
