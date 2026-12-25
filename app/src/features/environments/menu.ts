import {
  ArrowDown,
  ArrowUp,
  Check,
  CircleOff,
  CopyPlus,
  FolderOpen,
  Globe,
  Layers,
  PanelRight,
  Pencil,
  PencilLine,
  Plus,
  Trash2,
} from 'lucide-react';
import { removeItems, revealFile } from '@/features/parts/items';
import { t } from '@/i18n';
import { itemMenu } from '@/shell/registry';
import { openItem } from '@/state/tabs';
import { GLOBALS, nodeOf, useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';
import type { MenuEntry } from '@/ui/Menu';
import {
  addEnvironment,
  duplicateEnvironment,
  shiftEnvironment,
  useEnvironmentsView,
} from './actions';

/** Menu của một dòng trong thanh bên. */
export function menuFor(id: string): MenuEntry[] {
  const node = nodeOf(id);
  if (!node) return [];
  const open: MenuEntry[] = [
    { label: t('Mở'), icon: Pencil, onSelect: () => openItem(id) },
    {
      label: t('Mở ở khung bên cạnh'),
      icon: PanelRight,
      onSelect: () => openItem(id, { beside: true }),
    },
  ];
  const reveal: MenuEntry = {
    label: t('Mở thư mục chứa file'),
    icon: FolderOpen,
    onSelect: () => void revealFile(id),
  };
  if (id === GLOBALS) return [...open, ...itemMenu([node]), '-', reveal];
  const { environments } = useTree.getState();
  const index = environments.indexOf(id);
  return [
    activeEnvironment() === id
      ? { label: t('Thôi dùng'), icon: CircleOff, onSelect: () => chooseEnvironment(null) }
      : { label: t('Dùng môi trường này'), icon: Check, onSelect: () => chooseEnvironment(id) },
    '-',
    ...open,
    ...itemMenu([node]),
    '-',
    {
      label: t('Đổi tên'),
      icon: PencilLine,
      onSelect: () => useEnvironmentsView.setState({ renaming: id }),
    },
    { label: t('Nhân bản'), icon: CopyPlus, onSelect: () => void duplicateEnvironment(id) },
    {
      label: t('Chuyển lên'),
      icon: ArrowUp,
      disabled: index <= 0,
      onSelect: () => void shiftEnvironment(id, -1),
    },
    {
      label: t('Chuyển xuống'),
      icon: ArrowDown,
      disabled: index >= environments.length - 1,
      onSelect: () => void shiftEnvironment(id, 1),
    },
    reveal,
    '-',
    { label: t('Xóa'), icon: Trash2, danger: true, onSelect: () => void removeItems([id]) },
  ];
}

/** Menu chọn môi trường ở thanh tiêu đề. */
export function pickerItems(): MenuEntry[] {
  const { environments, nodes } = useTree.getState();
  const active = activeEnvironment();
  const node = nodeOf(active);
  return [
    {
      label: t('Không dùng môi trường'),
      icon: CircleOff,
      checked: !active,
      onSelect: () => chooseEnvironment(null),
    },
    ...environments.flatMap((id): MenuEntry[] => {
      const one = nodes[id];
      if (!one) return [];
      return [
        {
          label: one.name,
          icon: Layers,
          color: one.color ?? undefined,
          checked: id === active,
          onSelect: () => chooseEnvironment(id),
        },
      ];
    }),
    '-',
    node && {
      label: t('Sửa “{name}”', { name: node.name }),
      icon: Pencil,
      onSelect: () => openItem(node.id),
    },
    { label: t('Biến toàn cục'), icon: Globe, onSelect: () => openItem(GLOBALS) },
    { label: t('Môi trường mới'), icon: Plus, onSelect: () => void addEnvironment() },
  ];
}
