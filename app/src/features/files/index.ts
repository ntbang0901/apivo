import { FileCode, FolderOpen } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { openFile } from '@/features/parts/openFile';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { activeItem, type TabData } from '@/state/tabs';
import { confirm } from '@/ui/dialogs';
import type { MenuEntry } from '@/ui/Menu';
import { FileLabel, FileTab } from './FileTab';
import { chooseFile } from './OtherFiles';
import { forget, isDirty, useFiles, watchFiles } from './state';
import { vietnamese } from './vietnamese';

watchFiles();

async function editYaml(id: string): Promise<void> {
  const found = await attempt(t("Couldn't open the file"), () => call('file.locate', { id }));
  if (found) openFile(found.path);
}

/** Closing a tab with unsaved text asks first. */
async function leave(tabs: TabData[]): Promise<boolean> {
  const open = useFiles.getState().open;
  const dirty = tabs.filter(({ id }) => isDirty(open[id]));
  if (dirty.length) {
    const isAgreed = await confirm({
      title: t('Close without saving the file?'),
      message: dirty.map(({ id }) => id).join(', '),
      confirmLabel: t('Discard edits'),
      danger: true,
    });
    if (!isAgreed) return false;
  }
  for (const { id } of tabs) forget(id);
  return true;
}

function entries(nodes: TreeNode[]): MenuEntry[] {
  const [first] = nodes;
  return [
    nodes.length === 1 &&
      first && {
        label: t('Edit YAML file'),
        icon: FileCode,
        onSelect: () => void editYaml(first.id),
      },
  ];
}

export const files: Feature = {
  id: 'files',
  vietnamese,
  tabs: [{ type: 'file', component: FileTab, label: FileLabel, name: (tab) => tab.id, leave }],
  itemMenus: [{ id: 'files', order: 96, entries }],
  commands: [
    {
      id: 'files.edit',
      title: () => t('Edit the YAML file of the open item'),
      icon: FileCode,
      enabled: () => activeItem() !== null,
      run: () => editYaml(activeItem() ?? ''),
    },
    {
      id: 'files.other',
      title: () => t('Edit another file in the workspace…'),
      icon: FolderOpen,
      menu: ['file', 355],
      run: chooseFile,
    },
  ],
};
