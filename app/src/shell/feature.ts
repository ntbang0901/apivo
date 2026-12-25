import { FolderOpen, Search, Settings, SquarePlus } from 'lucide-react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { closeWorkspace } from '@/state/session';
import { changeSettings, useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { activeItem, allTabs } from '@/state/tabs';
import { toggleArea } from './areas';
import { openPalette } from './CommandPalette';
import { ItemLabel, ItemTab } from './ItemTab';
import type { Command, Feature } from './registry';
import { save, saveAs } from './saving';
import { tabCommands } from './tabCommands';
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

async function saveAll(): Promise<void> {
  for (const { type, id } of allTabs()) {
    if (type === 'item' && useDocs.getState().docs[id]?.dirty && !(await save(id))) return;
  }
}

const commands: Command[] = [
  {
    id: 'app.search',
    title: () => t('Tìm nhanh'),
    shortcut: 'Mod+K',
    icon: Search,
    hidden: true,
    menu: ['view', 100],
    run: () => openPalette(),
  },
  {
    id: 'app.commands',
    title: () => t('Mở bảng lệnh'),
    shortcut: 'Mod+Shift+P',
    hidden: true,
    menu: ['view', 110],
    run: () => openPalette('>'),
  },
  {
    id: 'app.settings',
    title: () => t('Mở cài đặt'),
    shortcut: 'Mod+,',
    icon: Settings,
    menu: ['app', 100],
    run: () => openSettings(),
  },
  {
    id: 'file.save',
    title: () => t('Lưu'),
    shortcut: 'Mod+S',
    enabled: hasItem,
    menu: ['file', 300],
    run: withItem(save),
  },
  {
    id: 'file.saveAs',
    title: () => t('Lưu thành request khác'),
    shortcut: 'Mod+Shift+S',
    enabled: hasItem,
    menu: ['file', 310],
    run: withItem(saveAs),
  },
  {
    id: 'file.saveAll',
    title: () => t('Lưu tất cả'),
    shortcut: 'Mod+Alt+S',
    menu: ['file', 320],
    run: saveAll,
  },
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
    id: 'view.zoomIn',
    title: () => t('Phóng to'),
    shortcut: 'Mod+=',
    anywhere: true,
    menu: ['view', 400],
    run: () => zoomBy(ZOOM.step),
  },
  {
    id: 'view.zoomOut',
    title: () => t('Thu nhỏ'),
    shortcut: 'Mod+-',
    anywhere: true,
    menu: ['view', 410],
    run: () => zoomBy(-ZOOM.step),
  },
  {
    id: 'view.zoomReset',
    title: () => t('Về cỡ gốc'),
    shortcut: 'Mod+0',
    anywhere: true,
    menu: ['view', 420],
    run: () => changeSettings({ zoom: 100 }),
  },
  {
    id: 'workspace.create',
    title: () => t('Tạo workspace'),
    icon: SquarePlus,
    anywhere: true,
    menu: ['file', 200],
    run: () => startCreating(),
  },
  {
    id: 'workspace.open',
    title: () => t('Mở thư mục'),
    shortcut: 'Mod+O',
    icon: FolderOpen,
    anywhere: true,
    menu: ['file', 210],
    run: pickAndOpen,
  },
  {
    id: 'workspace.reload',
    title: () => t('Đọc lại mọi file của workspace'),
    menu: ['file', 500],
    run: () => call('workspace.reload'),
  },
  {
    id: 'workspace.close',
    title: () => t('Đóng workspace'),
    menu: ['file', 510],
    run: closeWorkspace,
  },
  ...tabCommands,
];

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
