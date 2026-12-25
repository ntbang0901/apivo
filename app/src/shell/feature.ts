import { FolderOpen, Search, Settings, SquarePlus } from 'lucide-react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { closeWorkspace } from '@/state/session';
import { changeSettings, useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import {
  activeItem,
  allTabs,
  reopenClosedTab,
  selectAt,
  selectNeighbour,
  splitTab,
  useTabs,
} from '@/state/tabs';
import { toggleArea } from './areas';
import { openPalette } from './CommandPalette';
import { closeTabs } from './closing';
import { ItemLabel, ItemTab } from './ItemTab';
import type { Command, Feature } from './registry';
import { save, saveAs } from './saving';
import { pickAndOpen, startCreating } from './workspaces';

const ZOOM = { min: 60, max: 200, step: 10 };

function zoomBy(step: number): void {
  const zoom = useSettings.getState().zoom + step;
  changeSettings({ zoom: Math.min(ZOOM.max, Math.max(ZOOM.min, zoom)) });
}

const withItem = (work: (id: string) => unknown) => () => {
  const id = activeItem();
  if (id) return work(id);
};
const hasItem = () => activeItem() !== null;
const hasTab = () => useTabs.getState().active !== null;

async function saveAll(): Promise<void> {
  for (const { type, id } of allTabs()) {
    if (type === 'item' && useDocs.getState().docs[id]?.dirty && !(await save(id))) return;
  }
}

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

const commands: Command[] = [
  {
    id: 'app.search',
    title: () => t('Tìm nhanh'),
    shortcut: 'Mod+K',
    icon: Search,
    hidden: true,
    run: () => openPalette(),
  },
  {
    id: 'app.commands',
    title: () => t('Mở bảng lệnh'),
    shortcut: 'Mod+Shift+P',
    hidden: true,
    run: () => openPalette('>'),
  },
  {
    id: 'app.settings',
    title: () => t('Mở cài đặt'),
    shortcut: 'Mod+,',
    icon: Settings,
    run: () => openSettings(),
  },
  {
    id: 'file.save',
    title: () => t('Lưu'),
    shortcut: 'Mod+S',
    enabled: hasItem,
    run: withItem(save),
  },
  {
    id: 'file.saveAs',
    title: () => t('Lưu thành request khác'),
    shortcut: 'Mod+Shift+S',
    enabled: hasItem,
    run: withItem(saveAs),
  },
  { id: 'file.saveAll', title: () => t('Lưu tất cả'), shortcut: 'Mod+Alt+S', run: saveAll },
  {
    id: 'tab.close',
    title: () => t('Đóng tab'),
    shortcut: 'Mod+W',
    enabled: hasTab,
    run: closeActive,
  },
  {
    id: 'tab.closeAll',
    title: () => t('Đóng tất cả tab'),
    enabled: hasTab,
    run: () => closeTabs(allTabs()),
  },
  {
    id: 'tab.reopen',
    title: () => t('Mở lại tab vừa đóng'),
    shortcut: 'Mod+Shift+T',
    run: reopenClosedTab,
  },
  {
    id: 'tab.next',
    title: () => t('Tab kế tiếp'),
    shortcut: 'Mod+Shift+]',
    run: () => selectNeighbour(1),
  },
  {
    id: 'tab.previous',
    title: () => t('Tab phía trước'),
    shortcut: 'Mod+Shift+[',
    run: () => selectNeighbour(-1),
  },
  {
    id: 'tab.splitRight',
    title: () => t('Tách tab sang phải'),
    enabled: hasTab,
    run: () => splitActive('right'),
  },
  {
    id: 'tab.splitDown',
    title: () => t('Tách tab xuống dưới'),
    enabled: hasTab,
    run: () => splitActive('bottom'),
  },
  {
    id: 'view.sidebar',
    title: () => t('Bật tắt thanh bên'),
    shortcut: 'Mod+\\',
    run: () => toggleArea('sidebar'),
  },
  {
    id: 'view.drawer',
    title: () => t('Bật tắt khung dưới'),
    shortcut: 'Mod+J',
    run: () => toggleArea('drawer'),
  },
  {
    id: 'view.sidePanel',
    title: () => t('Bật tắt khung phải'),
    shortcut: 'Mod+Shift+\\',
    run: () => toggleArea('sidePanel'),
  },
  {
    id: 'view.layout',
    title: () => t('Đổi chỗ response: bên dưới hoặc bên phải'),
    shortcut: 'Mod+Alt+V',
    run: swapLayout,
  },
  {
    id: 'view.zoomIn',
    title: () => t('Phóng to'),
    shortcut: 'Mod+=',
    run: () => zoomBy(ZOOM.step),
  },
  {
    id: 'view.zoomOut',
    title: () => t('Thu nhỏ'),
    shortcut: 'Mod+-',
    run: () => zoomBy(-ZOOM.step),
  },
  {
    id: 'view.zoomReset',
    title: () => t('Về cỡ gốc'),
    shortcut: 'Mod+0',
    run: () => changeSettings({ zoom: 100 }),
  },
  {
    id: 'workspace.create',
    title: () => t('Tạo workspace'),
    icon: SquarePlus,
    run: () => startCreating(),
  },
  {
    id: 'workspace.open',
    title: () => t('Mở thư mục'),
    shortcut: 'Mod+O',
    icon: FolderOpen,
    run: pickAndOpen,
  },
  {
    id: 'workspace.reload',
    title: () => t('Đọc lại mọi file của workspace'),
    run: () => call('workspace.reload'),
  },
  { id: 'workspace.close', title: () => t('Đóng workspace'), run: closeWorkspace },
  ...numbered,
];

function closeActive(): Promise<boolean> | undefined {
  const { active } = useTabs.getState();
  return active ? closeTabs([active]) : undefined;
}

function splitActive(region: 'right' | 'bottom'): void {
  const { active } = useTabs.getState();
  if (active) splitTab(active, region);
}

function swapLayout(): void {
  const { requestLayout } = useSettings.getState();
  changeSettings({ requestLayout: requestLayout === 'rows' ? 'columns' : 'rows' });
}

/** Những lệnh và tab có sẵn của chính khung cửa sổ. */
export const shell: Feature = {
  id: 'shell',
  commands,
  tabs: [
    {
      type: 'item',
      component: ItemTab,
      label: ItemLabel,
    },
  ],
};
