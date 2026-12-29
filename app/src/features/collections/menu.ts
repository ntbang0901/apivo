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
import { duplicateExamples, reorderExamples } from '@/features/parts/examples';
import { revealFile } from '@/features/parts/items';
import { linkMenu } from '@/features/parts/linked';
import { t } from '@/i18n';
import { exampleMenu, itemMenu, runCommand } from '@/shell/registry';
import { saveAs } from '@/shell/saving';
import { openExample, openItem } from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import { addFolder, addRequest, duplicate, sortChildren } from './actions';
import type { Chosen } from './chosen';
import { canPaste, canPasteLinked, copyItems, paste, pasteLinked } from './clipboard';
import { duplicateDrafts, removeDrafts } from './drafts';
import { copyLink } from './links';
import { removeChosen } from './useTreeKeys';
import { byName, isStarred, setStarred, useTreeView } from './view';

/** The menu of the rows selected in the tree. */
export function menuFor(chosen: Chosen): MenuEntry[] {
  if (!chosen.ids.length) return [];
  if (chosen.type === 'item') return itemsMenu(chosen);
  if (chosen.type === 'draft') return draftsMenu(chosen);
  if (chosen.type === 'example') return examplesMenu(chosen);
  return chosen.type === 'drafts' ? draftGroupMenu(chosen) : [];
}

const open = (id: string): MenuEntry[] => [
  { label: t('Open'), icon: FolderOpen, onSelect: () => openItem(id) },
  {
    label: t('Open to the side'),
    icon: PanelRight,
    onSelect: () => openItem(id, { beside: true }),
  },
];

const rename = ({ row }: Chosen): MenuEntry => ({
  label: t('Rename'),
  icon: PencilLine,
  shortcut: 'F2',
  onSelect: () => useTreeView.setState({ renaming: row.key }),
});

const remove = (chosen: Chosen): MenuEntry => ({
  label: t('Delete'),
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
  const holds = !isItem(first.kind);
  return [
    ...(isOne && holds
      ? [
          { label: t('Add request'), icon: FilePlus2, onSelect: () => void addRequest(id) },
          { label: t('Add folder'), icon: FolderPlus, onSelect: () => void addFolder(id) },
          '-' as const,
        ]
      : []),
    ...(isOne ? open(id) : []),
    nodes.every(({ kind }) => kind === 'collection') && star(ids),
    ...itemMenu(nodes),
    '-',
    isOne && rename(chosen),
    {
      label: t('Duplicate'),
      icon: CopyPlus,
      shortcut: 'Mod+D',
      onSelect: () => void duplicate(ids),
    },
    { label: t('Copy'), icon: Copy, shortcut: 'Mod+C', onSelect: () => copyItems(ids) },
    { label: t('Cut'), icon: Scissors, shortcut: 'Mod+X', onSelect: () => copyItems(ids, true) },
    isOne && {
      label: t('Paste'),
      icon: ClipboardPaste,
      shortcut: 'Mod+V',
      disabled: !canPaste(id),
      onSelect: () => void paste(id),
    },
    isOne && {
      label: t('Paste as link'),
      icon: Link2,
      disabled: !canPasteLinked(id),
      onSelect: () => void pasteLinked(id),
    },
    isOne && first.link && { label: t('Original'), icon: Link2, items: linkMenu(first) },
    isOne && sort(first),
    isOne && {
      label: t('Open containing folder'),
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
    label: all ? t('Unstar') : t('Star'),
    icon: all ? StarOff : Star,
    onSelect: () => setStarred(ids, !all),
  };
}

function sort({ id, kind, name, children, examples }: TreeNode): MenuEntry {
  const isRequest = kind === 'request';
  if ((isRequest ? examples : children).length < 2) return null;
  if (isRequest) {
    return {
      label: t('Sort examples by name'),
      icon: ArrowDownAZ,
      onSelect: () => void sortExamples(id, name),
    };
  }
  return {
    label: t('Sort contents'),
    icon: ArrowDownUp,
    items: [
      { label: t('By name'), onSelect: () => void sortChildren(id, 'name') },
      { label: t('By method'), onSelect: () => void sortChildren(id, 'method') },
    ],
  };
}

function draftsMenu(chosen: Chosen): MenuEntry[] {
  const { ids, row } = chosen;
  const isOne = ids.length === 1;
  return [
    ...(isOne ? open(row.node.id) : []),
    isOne && {
      label: t('Save to…'),
      icon: FolderInput,
      onSelect: () => void saveAs(row.node.id),
    },
    '-',
    isOne && rename(chosen),
    {
      label: t('Duplicate'),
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
    { label: t('New request'), icon: Plus, onSelect: () => runCommand('request.new') },
    '-',
    {
      label: t('Delete all drafts'),
      icon: Trash2,
      danger: true,
      onSelect: () => removeDrafts(row.node.children),
    },
  ];
}

const sortExamples = (request: string, name: string) =>
  reorderExamples(
    request,
    (list) => list.toSorted((a, b) => byName(a.name, b.name)),
    t('Sorted the examples of “{name}” by name', { name }),
  );

function examplesMenu(chosen: Chosen): MenuEntry[] {
  const { ids, row } = chosen;
  const [first = ''] = ids;
  const isOne = ids.length === 1;
  return [
    ...(isOne
      ? [
          { label: t('Open'), icon: FolderOpen, onSelect: () => openExample(first) },
          {
            label: t('Open to the side'),
            icon: PanelRight,
            onSelect: () => openExample(first, { beside: true }),
          },
        ]
      : []),
    ...exampleMenu(row.node.id, ids),
    '-',
    isOne && rename(chosen),
    {
      label: t('Duplicate'),
      icon: CopyPlus,
      shortcut: 'Mod+D',
      onSelect: () => void duplicateExamples(row.node.id, ids),
    },
    isOne && {
      label: t('Copy link'),
      icon: Link,
      disabled: row.node.revision === '',
      onSelect: () => void copyLink(row.node.id, first),
    },
    '-',
    remove(chosen),
  ];
}
