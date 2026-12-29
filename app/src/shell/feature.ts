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
    title: () => t('New…'),
    shortcut: 'Mod+N',
    icon: Plus,
    menu: ['file', 90],
    run: openNewMenu,
  },
  {
    id: 'app.search',
    title: () => t('Quick search'),
    shortcut: 'Mod+K',
    icon: Search,
    hidden: true,
    menu: ['view', 100],
    run: () => openPalette(),
  },
  {
    id: 'app.commands',
    title: () => t('Open command palette'),
    shortcut: 'Mod+Shift+P',
    hidden: true,
    menu: ['view', 110],
    run: () => openPalette('>'),
  },
  {
    id: 'app.home',
    title: () => t('Home'),
    icon: House,
    menu: ['view', 120],
    run: () => openTab(HOME),
  },
  {
    id: 'app.settings',
    title: () => t('Open settings'),
    shortcut: 'Mod+,',
    icon: Settings,
    menu: ['app', 100],
    run: () => openSettings(),
  },
  {
    id: 'file.save',
    title: () => t('Save'),
    shortcut: 'Mod+S',
    enabled: () => editedItem() !== null,
    menu: ['file', 300],
    run: withItem(save, editedItem),
  },
  {
    id: 'file.saveAs',
    title: () => t('Save as another request'),
    shortcut: 'Mod+Shift+S',
    enabled: hasItem,
    menu: ['file', 310],
    run: withItem(saveAs),
  },
  {
    id: 'file.saveAll',
    title: () => t('Save all'),
    shortcut: 'Mod+Alt+S',
    menu: ['file', 320],
    run: saveAll,
  },
  ...layoutCommands,
  {
    id: 'view.zoomIn',
    title: () => t('Zoom in'),
    shortcut: 'Mod+=',
    anywhere: true,
    menu: ['view', 400],
    run: () => zoomBy(ZOOM.step),
  },
  {
    id: 'view.zoomOut',
    title: () => t('Zoom out'),
    shortcut: 'Mod+-',
    anywhere: true,
    menu: ['view', 410],
    run: () => zoomBy(-ZOOM.step),
  },
  {
    id: 'view.zoomReset',
    title: () => t('Reset zoom'),
    shortcut: 'Mod+0',
    anywhere: true,
    menu: ['view', 420],
    run: () => changeSettings({ zoom: 100 }),
  },
  {
    id: 'workspace.switch',
    title: () => t('Switch workspace'),
    shortcut: 'Mod+Shift+O',
    icon: FolderSync,
    menu: ['file', 190],
    run: () => useSwitcher.setState({ open: true }),
  },
  {
    id: 'workspace.create',
    title: () => t('Create workspace'),
    icon: SquarePlus,
    anywhere: true,
    menu: ['file', 200],
    run: () => startCreating(),
  },
  {
    id: 'workspace.open',
    title: () => t('Open folder'),
    shortcut: 'Mod+Alt+O',
    icon: FolderOpen,
    anywhere: true,
    menu: ['file', 210],
    run: pickAndOpen,
  },
  {
    id: 'workspace.reload',
    title: () => t('Reload every file in the workspace'),
    menu: ['file', 500],
    run: () => call('workspace.reload'),
  },
  {
    id: 'workspace.close',
    title: () => t('Close workspace'),
    menu: ['file', 510],
    run: closeWorkspace,
  },
  ...tabCommands,
  ...windowCommands,
];

/** The commands and tabs built into the window frame. */
export const shell: Feature = {
  id: 'shell',
  commands,
  title: [{ id: 'visits', side: 'left', order: 0, component: VisitButtons }],
  status: [
    {
      id: 'folder',
      title: () => t('Open folder'),
      side: 'left',
      order: 1,
      component: FolderStatus,
    },
    {
      id: 'globals',
      title: () => t('Globals'),
      side: 'right',
      order: 10,
      component: GlobalsStatus,
    },
    { id: 'tools', title: () => t('Tools'), side: 'right', order: 30, component: ToolsStatus },
    {
      id: 'layout',
      title: () => t('Layout'),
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
