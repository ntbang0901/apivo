import { ArrowRightLeft, FolderInput, ListChecks } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { useSession } from '@/state/session';
import { isGroup } from '@/state/tree';
import { isDialogOpen } from '@/ui/dialogs';
import type { MenuEntry } from '@/ui/Menu';
import { DropHint } from './DropHint';
import { EnvFileFact } from './EnvFileFact';
import { EnvFileStatus } from './EnvFileStatus';
import { english } from './english';
import { isImportOpen, openImport, openReview, takeFiles } from './open';
import { useImport } from './state';

export const importing: Feature = {
  id: 'import',
  english,
  commands: [
    {
      id: 'import.open',
      title: () => t('Nhập…'),
      shortcut: 'Mod+O',
      icon: FolderInput,
      menu: ['file', 130],
      run: () => openImport(),
    },
    {
      id: 'import.migrate',
      title: () => t('Chuyển từ app khác…'),
      icon: ArrowRightLeft,
      menu: ['file', 135],
      run: () => openImport({ page: 'migrate' }),
    },
    {
      id: 'import.review',
      title: () => t('Xem lại những chỗ cần để ý của lần nhập vừa rồi'),
      icon: ListChecks,
      enabled: () => Boolean(useImport.getState().finished?.done.notes.length),
      run: openReview,
    },
  ],
  creators: [
    {
      id: 'import',
      title: () => t('Nhập từ file'),
      icon: FolderInput,
      order: 40,
      command: 'import.open',
      run: () => openImport(),
    },
  ],
  itemMenus: [{ id: 'import', order: 40, entries: importInto }],
  fileDrops: [
    {
      id: 'import',
      order: 10,
      // Hộp thoại khác đang mở thì người dùng phải trả lời nó trước.
      accepts: () =>
        useSession.getState().phase === 'open' &&
        (isImportOpen() ? !useImport.getState().applying : !isDialogOpen()),
      overlay: DropHint,
      take: takeFiles,
    },
  ],
  environmentFacts: [{ id: 'envFile', order: 10, component: EnvFileFact }],
  status: [
    {
      id: 'envFile',
      title: () => t('File .env của môi trường'),
      side: 'left',
      order: 20,
      component: EnvFileStatus,
    },
  ],
};

function importInto([node, ...others]: TreeNode[]): MenuEntry[] {
  if (!node || others.length || !isGroup(node.kind)) return [];
  return [
    {
      label: t('Nhập vào đây…'),
      icon: FolderInput,
      onSelect: () => openImport({ place: node.id }),
    },
  ];
}
