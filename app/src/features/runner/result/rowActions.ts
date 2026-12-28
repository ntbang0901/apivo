import { Copy, FolderOpen, RotateCw } from 'lucide-react';
import type { RunItemInfo, RunRow } from '@/engine/api';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { copyText } from '@/ui/copy';
import type { MenuEntry } from '@/ui/Menu';
import type { Loaded } from '../runs';
import { canRunAgain, runAgain } from '../start';

export function openRequest(items: RunItemInfo[], { item }: RunRow): void {
  const node = nodeOf(items[item]?.id);
  if (node) openItem(node.id);
}

export function rowMenu(tab: string, loaded: Loaded, row: RunRow): MenuEntry[] {
  const node = nodeOf(loaded.items[row.item]?.id);
  return [
    node && {
      label: t('Open request'),
      icon: FolderOpen,
      onSelect: () => openItem(node.id),
    },
    canRunAgain(loaded) && {
      label: t('Rerun this row'),
      icon: RotateCw,
      shortcut: 'R',
      onSelect: () => void runAgain(tab, loaded, [row]),
    },
    row.problem !== null && {
      label: t('Copy error'),
      icon: Copy,
      onSelect: () => void copyText(row.problem ?? ''),
    },
  ];
}
