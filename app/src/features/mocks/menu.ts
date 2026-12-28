import {
  Copy,
  CopyPlus,
  FileCode2,
  FolderOpen,
  PencilLine,
  Play,
  Server,
  Square,
  Trash2,
} from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { duplicateItems, removeItems, revealFile } from '@/features/parts/items';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { nameOf, nodeOf } from '@/state/tree';
import { confirm } from '@/ui/dialogs';
import type { MenuEntry } from '@/ui/Menu';
import { copiesData, makeMock, mocksOf } from './make';
import { copyUrl, runningMock, startMock, stopMock, useMocks } from './state';
import { toCode } from './toCode';

/** Địa chỉ của mock, đang chạy hay chưa. */
export const urlOf = (id: string): string =>
  runningMock(id)?.url ?? `http://localhost:${nodeOf(id)?.mock?.port ?? 4500}`;

/** Menu của một dòng trong thanh bên. */
export function menuFor(id: string): MenuEntry[] {
  const node = nodeOf(id);
  if (!node) return [];
  const canBeCode = node.mock?.answers === 'examples' && Boolean(node.mock.collection);
  return [
    runningMock(id)
      ? { label: t('Stop'), icon: Square, onSelect: () => void stopMock(id) }
      : { label: t('Run'), icon: Play, onSelect: () => void startMock(id) },
    { label: t('Copy URL'), icon: Copy, onSelect: () => void copyUrl(urlOf(id)) },
    '-',
    { label: t('Open'), icon: Server, onSelect: () => openItem(id) },
    { label: t('Open containing folder'), icon: FolderOpen, onSelect: () => void revealFile(id) },
    {
      label: t('Rename'),
      icon: PencilLine,
      onSelect: () => useMocks.setState({ renaming: id }),
    },
    { label: t('Duplicate'), icon: CopyPlus, onSelect: () => void duplicateItems([id]) },
    ...(canBeCode
      ? [{ label: t('Convert to code'), icon: FileCode2, onSelect: () => void toCode(id) }]
      : []),
    '-',
    { label: t('Delete'), icon: Trash2, danger: true, onSelect: () => void removeItems([id]) },
  ];
}

/** Mục trong menu của collection: một lần bấm là có mock đang chạy. */
export function collectionEntries(nodes: TreeNode[]): MenuEntry[] {
  const [node] = nodes;
  if (nodes.length !== 1 || node?.kind !== 'collection' || node.problem) return [];
  const make = () => void makeMock({ type: 'collection', id: node.id });
  const known = mocksOf(node.id);
  if (!known.length) return [{ label: t('Build mock'), icon: Server, onSelect: make }];
  return [
    ...known.map((id) => ({
      label: t('Open mock {name}', { name: nameOf(nodeOf(id) ?? { id, name: '' }) }),
      icon: Server,
      onSelect: () => openItem(id),
    })),
    { label: t('Build another mock'), icon: CopyPlus, onSelect: make },
  ];
}

export function datasetEntries(nodes: TreeNode[]): MenuEntry[] {
  const [node] = nodes;
  if (!node || node.problem) return [];
  const make = async () => {
    const isAgreed = await confirm({
      title: t('Build a mock from {name}?', { name: nameOf(node) }),
      message: copiesData(),
      confirmLabel: t('Build mock'),
    });
    if (isAgreed) await makeMock({ type: 'dataset', id: node.id });
  };
  return [{ label: t('Build mock'), icon: Server, onSelect: () => void make() }];
}
