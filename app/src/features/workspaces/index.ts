import { FolderPlus, Folders, SlidersHorizontal } from 'lucide-react';
import { createElement } from 'react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { useSession } from '@/state/session';
import { openTab } from '@/state/tabs';
import { openDialog } from '@/ui/dialogs';
import { english } from './english';
import { TakeDialog } from './TakeDialog';
import { WorkspaceSettings, WorkspaceSettingsLabel } from './WorkspaceSettings';
import { WorkspacesLabel, WorkspacesPage } from './WorkspacesPage';

const openTaking = () => openDialog((close) => createElement(TakeDialog, { close }));

export const workspaces: Feature = {
  id: 'workspaces',
  english,
  tabs: [
    { type: 'workspaces', component: WorkspacesPage, label: WorkspacesLabel },
    { type: 'workspace', component: WorkspaceSettings, label: WorkspaceSettingsLabel },
  ],
  commands: [
    {
      id: 'workspace.manage',
      title: () => t('Tất cả workspace'),
      icon: Folders,
      menu: ['file', 220],
      run: () => openTab({ type: 'workspaces', id: 'workspaces' }),
    },
    {
      id: 'workspace.settings',
      title: () => t('Cài đặt workspace này'),
      icon: SlidersHorizontal,
      menu: ['file', 230],
      run: () => {
        const { workspace } = useSession.getState();
        if (workspace) openTab({ type: 'workspace', id: workspace.id });
      },
    },
    {
      id: 'workspace.take',
      title: () => t('Thêm từ workspace khác…'),
      icon: FolderPlus,
      menu: ['file', 140],
      run: openTaking,
    },
  ],
  creators: [
    {
      id: 'take',
      title: () => t('Từ workspace khác'),
      icon: FolderPlus,
      order: 50,
      command: 'workspace.take',
      run: openTaking,
    },
  ],
};
