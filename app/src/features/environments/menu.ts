import {
  ArrowDown,
  ArrowUp,
  Check,
  CircleOff,
  Columns3,
  CopyPlus,
  FolderOpen,
  Layers,
  Palette,
  PanelRight,
  Pencil,
  PencilLine,
  Pin,
  PinOff,
  Star,
  Trash2,
} from 'lucide-react';
import { attempt, removeItems, revealFile } from '@/features/parts/items';
import { t } from '@/i18n';
import { itemMenu } from '@/shell/registry';
import { amendItem } from '@/state/docs';
import { collectionOf, makeDefault, pin, pinsOf, unpin } from '@/state/pins';
import { openItem, useTabs } from '@/state/tabs';
import { GLOBALS, nodeOf, useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';
import type { MenuEntry } from '@/ui/Menu';
import {
  duplicateEnvironment,
  openCompare,
  shiftEnvironment,
  useEnvironmentsView,
} from './actions';
import { COLORS } from './colors';

function colorMenu(id: string): MenuEntry {
  const current = nodeOf(id)?.color ?? '';
  const paint = (color: string) =>
    void attempt(t('Chưa đổi được màu'), () =>
      amendItem<'environment'>(id, (doc) => ({ ...doc, color })),
    );
  return {
    label: t('Màu'),
    icon: Palette,
    items: [{ value: '', name: () => t('Không màu') }, ...COLORS].map(({ value, name }) => ({
      label: name(),
      icon: value ? Layers : CircleOff,
      color: value || undefined,
      checked: value === current,
      onSelect: () => paint(value),
    })),
  };
}

/** Ghim vào collection đang mở, để lần sau tới đó là có ngay môi trường nên dùng. */
function pinMenu(id: string): MenuEntry[] {
  const active = useTabs.getState().active;
  const collection = active?.type === 'item' ? collectionOf(active.id) : null;
  const name = nodeOf(collection)?.name;
  if (!collection || name === undefined) return [];
  const pins = pinsOf(collection);
  const change = (work: typeof pin) => () =>
    void attempt(t('Chưa đổi được môi trường được ghim'), () => work(collection, id));
  if (!pins.includes(id)) {
    return [{ label: t('Ghim vào {name}', { name }), icon: Pin, onSelect: change(pin) }];
  }
  return [
    pins[0] !== id && {
      label: t('Đặt làm mặc định của {name}', { name }),
      icon: Star,
      onSelect: change(makeDefault),
    },
    { label: t('Bỏ ghim khỏi {name}', { name }), icon: PinOff, onSelect: change(unpin) },
  ];
}

/** Menu của một dòng trong bộ chọn ở thanh tiêu đề. */
export const pickerMenu = (id: string): MenuEntry[] => [
  { label: t('Mở'), icon: Pencil, onSelect: () => leavePicker(() => openItem(id)) },
  {
    label: t('Nhân bản'),
    icon: CopyPlus,
    onSelect: () => leavePicker(() => void duplicateEnvironment(id)),
  },
  colorMenu(id),
  ...pinMenu(id),
];

/** Đóng bộ chọn trước, không thì con trỏ bị trả về nút của nó sau khi thứ khác đã mở. */
export function leavePicker(work: () => void): void {
  useEnvironmentsView.setState({ picking: false });
  work();
}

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
    colorMenu(id),
    ...pinMenu(id),
    environments.length > 1 && {
      label: t('So sánh các môi trường'),
      icon: Columns3,
      onSelect: openCompare,
    },
    '-',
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
