import {
  ArrowDownAZ,
  ArrowDownUp,
  ClipboardPaste,
  Copy,
  CopyPlus,
  FilePlus2,
  FolderInput,
  FolderOpen,
  FolderPlus,
  Link,
  Link2,
  PanelRight,
  PencilLine,
  Plus,
  Scissors,
  Star,
  StarOff,
  Trash2,
} from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { revealFile } from '@/features/parts/items';
import { linkMenu } from '@/features/parts/linked';
import { t } from '@/i18n';
import { itemMenu, runCommand } from '@/shell/registry';
import { saveAs } from '@/shell/saving';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import { addFolder, addRequest, duplicate, sortChildren } from './actions';
import type { Chosen } from './chosen';
import { canPaste, canPasteLinked, copyItems, paste, pasteLinked } from './clipboard';
import { duplicateDrafts, removeDrafts } from './drafts';
import { duplicateExamples, sortExamples } from './examples';
import { copyLink } from './links';
import { removeChosen } from './useTreeKeys';
import { isStarred, setStarred, useTreeView } from './view';

/** Menu của những dòng đang chọn trong cây. */
export function menuFor(chosen: Chosen): MenuEntry[] {
  if (!chosen.ids.length) return [];
  if (chosen.type === 'item') return itemsMenu(chosen);
  if (chosen.type === 'draft') return draftsMenu(chosen);
  if (chosen.type === 'example') return examplesMenu(chosen);
  return chosen.type === 'drafts' ? draftGroupMenu(chosen) : [];
}

const open = (id: string): MenuEntry[] => [
  { label: t('Mở'), icon: FolderOpen, onSelect: () => openItem(id) },
  {
    label: t('Mở ở khung bên cạnh'),
    icon: PanelRight,
    onSelect: () => openItem(id, { beside: true }),
  },
];

const rename = ({ row }: Chosen): MenuEntry => ({
  label: t('Đổi tên'),
  icon: PencilLine,
  shortcut: 'F2',
  onSelect: () => useTreeView.setState({ renaming: row.key }),
});

const remove = (chosen: Chosen): MenuEntry => ({
  label: t('Xóa'),
  icon: Trash2,
  shortcut: 'Mod+Backspace',
  danger: true,
  onSelect: () => void removeChosen(chosen),
});

function itemsMenu(chosen: Chosen): MenuEntry[] {
  const { ids } = chosen;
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
    ...(isOne ? open(id) : []),
    nodes.every(({ kind }) => kind === 'collection') && star(ids),
    ...itemMenu(nodes),
    '-',
    isOne && rename(chosen),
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
    isOne && {
      label: t('Dán thành liên kết'),
      icon: Link2,
      disabled: !canPasteLinked(id),
      onSelect: () => void pasteLinked(id),
    },
    isOne && first.link && { label: t('Bản gốc'), icon: Link2, items: linkMenu(first) },
    isOne && sort(first),
    isOne && {
      label: t('Mở thư mục chứa file'),
      icon: FolderOpen,
      onSelect: () => void revealFile(id),
    },
    '-',
    remove(chosen),
  ];
}

function star(ids: string[]): MenuEntry {
  const all = ids.every(isStarred);
  return {
    label: all ? t('Bỏ sao') : t('Đánh dấu sao'),
    icon: all ? StarOff : Star,
    onSelect: () => setStarred(ids, !all),
  };
}

function sort({ id, kind, children, examples }: TreeNode): MenuEntry {
  const isRequest = kind === 'request';
  if ((isRequest ? examples : children).length < 2) return null;
  if (isRequest) {
    return {
      label: t('Sắp các mẫu theo tên'),
      icon: ArrowDownAZ,
      onSelect: () => void sortExamples(id),
    };
  }
  return {
    label: t('Sắp xếp bên trong'),
    icon: ArrowDownUp,
    items: [
      { label: t('Theo tên'), onSelect: () => void sortChildren(id, 'name') },
      { label: t('Theo method'), onSelect: () => void sortChildren(id, 'method') },
    ],
  };
}

function draftsMenu(chosen: Chosen): MenuEntry[] {
  const { ids, row } = chosen;
  const isOne = ids.length === 1;
  return [
    ...(isOne ? open(row.node.id) : []),
    isOne && {
      label: t('Lưu vào…'),
      icon: FolderInput,
      onSelect: () => void saveAs(row.node.id),
    },
    '-',
    isOne && rename(chosen),
    {
      label: t('Nhân bản'),
      icon: CopyPlus,
      shortcut: 'Mod+D',
      onSelect: () => duplicateDrafts(ids),
    },
    '-',
    remove(chosen),
  ];
}

function draftGroupMenu({ row }: Chosen): MenuEntry[] {
  return [
    { label: t('Request mới'), icon: Plus, onSelect: () => runCommand('request.new') },
    '-',
    {
      label: t('Xóa mọi nháp'),
      icon: Trash2,
      danger: true,
      onSelect: () => removeDrafts(row.node.children),
    },
  ];
}

function examplesMenu(chosen: Chosen): MenuEntry[] {
  const { ids, row } = chosen;
  const isOne = ids.length === 1;
  return [
    isOne && { label: t('Mở'), icon: FolderOpen, onSelect: () => openItem(row.node.id) },
    '-',
    isOne && rename(chosen),
    {
      label: t('Nhân bản'),
      icon: CopyPlus,
      shortcut: 'Mod+D',
      onSelect: () => void duplicateExamples(row.node.id, ids),
    },
    isOne && {
      label: t('Sao chép link'),
      icon: Link,
      onSelect: () => void copyLink(row.node.id, ids[0]),
    },
    '-',
    remove(chosen),
  ];
}
