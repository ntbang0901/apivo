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
import { isImportOpen, openImport, openReview, takeFiles } from './open';
import { useImport } from './state';
import { vietnamese } from './vietnamese';

export const importing: Feature = {
  id: 'import',
  vietnamese,
  commands: [
    {
      id: 'import.open',
      title: () => t('Import…'),
      shortcut: 'Mod+O',
      icon: FolderInput,
      menu: ['file', 130],
      run: () => openImport(),
    },
    {
      id: 'import.migrate',
      title: () => t('Migrate from another app…'),
      icon: ArrowRightLeft,
      menu: ['file', 135],
      run: () => openImport({ page: 'migrate' }),
    },
    {
      id: 'import.review',
      title: () => t('Review notes of the last import'),
      icon: ListChecks,
      enabled: () => Boolean(useImport.getState().finished?.done.notes.length),
      run: openReview,
    },
  ],
  creators: [
    {
      id: 'import',
      title: () => t('Import from a file'),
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
      // While another dialog is open the user has to answer it first.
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
      title: () => t("Environment's .env file"),
      side: 'left',
      order: 25,
      component: EnvFileStatus,
    },
  ],
};

function importInto([node, ...others]: TreeNode[]): MenuEntry[] {
  if (!node || others.length || !isGroup(node.kind)) return [];
  return [
    {
      label: t('Import here…'),
      icon: FolderInput,
      onSelect: () => openImport({ place: node.id }),
    },
  ];
}
