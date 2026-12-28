import { FolderOpen, FolderSync, House, Plus, Search, Settings, SquarePlus } from 'lucide-react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { hasUnsaved } from '@/state/drafts';
import { itemOf } from '@/state/examples';
import { closeWorkspace } from '@/state/session';
import { changeSettings, useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { activeItem, allTabs, editedItem, openTab } from '@/state/tabs';
import { openPalette } from './CommandPalette';
import { FolderStatus } from './FolderStatus';
import { GlobalsStatus } from './GlobalsStatus';
import { ItemLabel, ItemTab } from './ItemTab';
import { LayoutStatus } from './LayoutStatus';
import { layoutCommands } from './layoutCommands';
import { openNewMenu } from './NewMenu';
import type { Command, Feature } from './registry';
import { HOME, HomeLabel, StartPage } from './StartPage';
import { save, saveAs } from './saving';
import { ToolsStatus } from './ToolsStatus';
import { tabCommands } from './tabCommands';
import { VisitButtons } from './VisitButtons';
import { useSwitcher } from './WorkspaceSwitcher';
import { windowCommands } from './windowCommands';
import { pickAndOpen, startCreating } from './workspaces';

const ZOOM = { min: 60, max: 200, step: 10 };

function zoomBy(step: number): void {
  const zoom = useSettings.getState().zoom + step;
  changeSettings({ zoom: Math.min(ZOOM.max, Math.max(ZOOM.min, zoom)) });
}

const withItem =
  (work: (id: string) => unknown, chosen = activeItem) =>
  () => {
    const id = chosen();
    if (id) return work(id);
  };
const hasItem = () => activeItem() !== null;

async function saveAll(): Promise<void> {
  for (const id of new Set(allTabs().map(itemOf))) {
    if (id && hasUnsaved(docOf(id)) && !(await save(id))) return;
  }
}

const commands: Command[] = [
  {
    id: 'app.new',
    title: () => t('Tạo mới…'),
    shortcut: 'Mod+N',
    icon: Plus,
    menu: ['file', 90],
    run: openNewMenu,
  },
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
    id: 'app.home',
    title: () => t('Trang chủ'),
    icon: House,
    menu: ['view', 120],
    run: () => openTab(HOME),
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
    enabled: () => editedItem() !== null,
    menu: ['file', 300],
    run: withItem(save, editedItem),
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
  ...layoutCommands,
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
    id: 'workspace.switch',
    title: () => t('Đổi workspace'),
    shortcut: 'Mod+Shift+O',
    icon: FolderSync,
    menu: ['file', 190],
    run: () => useSwitcher.setState({ open: true }),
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
    shortcut: 'Mod+Alt+O',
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
  ...windowCommands,
];

/** Những lệnh và tab có sẵn của chính khung cửa sổ. */
export const shell: Feature = {
  id: 'shell',
  commands,
  title: [{ id: 'visits', side: 'left', order: 0, component: VisitButtons }],
  status: [
    {
      id: 'folder',
      title: () => t('Mở thư mục'),
      side: 'left',
      order: 1,
      component: FolderStatus,
    },
    {
      id: 'globals',
      title: () => t('Biến toàn cục'),
      side: 'right',
      order: 10,
      component: GlobalsStatus,
    },
    { id: 'tools', title: () => t('Công cụ'), side: 'right', order: 30, component: ToolsStatus },
    {
      id: 'layout',
      title: () => t('Bố cục'),
      side: 'right',
      order: 90,
      component: LayoutStatus,
    },
  ],
  tabs: [
    {
      type: 'item',
      component: ItemTab,
      label: ItemLabel,
    },
    { type: 'home', component: StartPage, label: HomeLabel },
  ],
};
