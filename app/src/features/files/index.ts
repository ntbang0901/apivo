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
import { english } from './english';
import { FileLabel, FileTab } from './FileTab';
import { chooseFile } from './OtherFiles';
import { forget, isDirty, useFiles, watchFiles } from './state';

watchFiles();

async function editYaml(id: string): Promise<void> {
  const found = await attempt(t('Chưa mở được file'), () => call('file.locate', { id }));
  if (found) openFile(found.path);
}

/** Đóng tab còn chữ chưa lưu thì hỏi trước. */
async function leave(tabs: TabData[]): Promise<boolean> {
  const open = useFiles.getState().open;
  const dirty = tabs.filter(({ id }) => isDirty(open[id]));
  if (dirty.length) {
    const isAgreed = await confirm({
      title: t('Đóng mà không lưu file?'),
      message: dirty.map(({ id }) => id).join(', '),
      confirmLabel: t('Bỏ chữ đã sửa'),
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
        label: t('Sửa file YAML'),
        icon: FileCode,
        onSelect: () => void editYaml(first.id),
      },
  ];
}

export const files: Feature = {
  id: 'files',
  english,
  tabs: [{ type: 'file', component: FileTab, label: FileLabel, name: (tab) => tab.id, leave }],
  itemMenus: [{ id: 'files', order: 96, entries }],
  commands: [
    {
      id: 'files.edit',
      title: () => t('Sửa file YAML của phần tử đang mở'),
      icon: FileCode,
      enabled: () => activeItem() !== null,
      run: () => editYaml(activeItem() ?? ''),
    },
    {
      id: 'files.other',
      title: () => t('Sửa file khác trong workspace…'),
      icon: FolderOpen,
      menu: ['file', 355],
      run: chooseFile,
    },
  ],
};
