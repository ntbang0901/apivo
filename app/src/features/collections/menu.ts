import {
  ArrowDownAZ,
  ClipboardPaste,
  Copy,
  CopyPlus,
  FilePlus2,
  FolderOpen,
  FolderPlus,
  PanelRight,
  PencilLine,
  Scissors,
  Trash2,
} from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { removeItems, revealFile } from '@/features/parts/items';
import { t } from '@/i18n';
import { itemMenu } from '@/shell/registry';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import {
  addFolder,
  addRequest,
  canPaste,
  copyItems,
  duplicate,
  paste,
  sortByName,
} from './actions';
import { useTreeView } from './view';

/** Menu của những phần tử đang chọn trong cây. */
export function menuFor(ids: string[]): MenuEntry[] {
  const nodes = ids.map(nodeOf).filter((node): node is TreeNode => node !== undefined);
  const [first] = nodes;
  if (!first) return [];
  const { id } = first;
  const isOne = nodes.length === 1;
  const isGroup = first.kind !== 'request';
  return [
    ...(isOne && isGroup
      ? [
          { label: t('Thêm request'), icon: FilePlus2, onSelect: () => void addRequest(id) },
          { label: t('Thêm folder'), icon: FolderPlus, onSelect: () => void addFolder(id) },
          '-' as const,
        ]
      : []),
    isOne && { label: t('Mở'), icon: FolderOpen, onSelect: () => openItem(id) },
    isOne && {
      label: t('Mở ở khung bên cạnh'),
      icon: PanelRight,
      onSelect: () => openItem(id, { beside: true }),
    },
    ...itemMenu(nodes),
    '-',
    isOne && {
      label: t('Đổi tên'),
      icon: PencilLine,
      shortcut: 'F2',
      onSelect: () => useTreeView.setState({ renaming: id }),
    },
    {
      label: t('Nhân bản'),
      icon: CopyPlus,
      shortcut: 'Mod+D',
      onSelect: () => void duplicate(ids),
    },
    { label: t('Sao chép'), icon: Copy, shortcut: 'Mod+C', onSelect: () => copyItems(ids) },
    { label: t('Cắt'), icon: Scissors, shortcut: 'Mod+X', onSelect: () => copyItems(ids, true) },
    isOne && {
      label: t('Dán'),
      icon: ClipboardPaste,
      shortcut: 'Mod+V',
      disabled: !canPaste(id),
      onSelect: () => void paste(id),
    },
    isOne &&
      isGroup && {
        label: t('Sắp xếp theo tên'),
        icon: ArrowDownAZ,
        disabled: first.children.length < 2,
        onSelect: () => void sortByName(id),
      },
    isOne && {
      label: t('Mở thư mục chứa file'),
      icon: FolderOpen,
      onSelect: () => void revealFile(id),
    },
    '-',
    {
      label: t('Xóa'),
      icon: Trash2,
      shortcut: 'Mod+Backspace',
      danger: true,
      onSelect: () => void removeItems(ids),
    },
  ];
}
