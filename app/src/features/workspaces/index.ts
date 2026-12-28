import { FolderInput, FolderPlus, Folders, NotebookPen, SlidersHorizontal } from 'lucide-react';
import { createElement } from 'react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { startCreating } from '@/shell/workspaces';
import { openScratch, useSession } from '@/state/session';
import { openTab } from '@/state/tabs';
import { openDialog } from '@/ui/dialogs';
import { AbsorbDialog } from './AbsorbDialog';
import { TakeDialog } from './TakeDialog';
import { vietnamese } from './vietnamese';
import { WorkspaceSettings, WorkspaceSettingsLabel } from './WorkspaceSettings';
import { WorkspacesLabel, WorkspacesPage } from './WorkspacesPage';

const openTaking = () => openDialog((close) => createElement(TakeDialog, { close }));

const inScratch = () => useSession.getState().workspace?.scratch === true;

export const workspaces: Feature = {
  id: 'workspaces',
  vietnamese,
  tabs: [
    { type: 'workspaces', component: WorkspacesPage, label: WorkspacesLabel },
    { type: 'workspace', component: WorkspaceSettings, label: WorkspaceSettingsLabel },
  ],
  commands: [
    {
      id: 'workspace.manage',
      title: () => t('All workspaces'),
      icon: Folders,
      menu: ['file', 220],
      run: () => openTab({ type: 'workspaces', id: 'workspaces' }),
    },
    {
      id: 'workspace.settings',
      title: () => t('Workspace settings'),
      icon: SlidersHorizontal,
      menu: ['file', 230],
      run: () => {
        const { workspace } = useSession.getState();
        if (workspace) openTab({ type: 'workspace', id: workspace.id });
      },
    },
    {
      id: 'workspace.scratch',
      title: () => t('Open the scratch space'),
      icon: NotebookPen,
      anywhere: true,
      menu: ['file', 205],
      enabled: () => !inScratch(),
      run: openScratch,
    },
    {
      id: 'workspace.promote',
      title: () => t('Create a workspace from the scratch space…'),
      icon: FolderPlus,
      enabled: inScratch,
      run: () => startCreating(),
    },
    {
      id: 'workspace.absorb',
      title: () => t('Move the scratch space into an existing workspace…'),
      icon: FolderInput,
      enabled: inScratch,
      run: () => openDialog((close) => createElement(AbsorbDialog, { close })),
    },
    {
      id: 'workspace.take',
      title: () => t('Add from another workspace…'),
      icon: FolderPlus,
      menu: ['file', 140],
      run: openTaking,
    },
  ],
  creators: [
    {
      id: 'take',
      title: () => t('From another workspace'),
      icon: FolderPlus,
      order: 50,
      command: 'workspace.take',
      run: openTaking,
    },
  ],
};
