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
    void attempt(t("Couldn't change the color"), () =>
      amendItem<'environment'>(id, (doc) => ({ ...doc, color })),
    );
  return {
    label: t('Color'),
    icon: Palette,
    items: [{ value: '', name: () => t('No color') }, ...COLORS].map(({ value, name }) => ({
      label: name(),
      icon: value ? Layers : CircleOff,
      color: value || undefined,
      checked: value === current,
      onSelect: () => paint(value),
    })),
  };
}

/** Pins to the open collection, so next time the right environment is there at once. */
function pinMenu(id: string): MenuEntry[] {
  const active = useTabs.getState().active;
  const collection = active?.type === 'item' ? collectionOf(active.id) : null;
  const name = nodeOf(collection)?.name;
  if (!collection || name === undefined) return [];
  const pins = pinsOf(collection);
  const change = (work: typeof pin) => () =>
    void attempt(t("Couldn't change the pinned environments"), () => work(collection, id));
  if (!pins.includes(id)) {
    return [{ label: t('Pin to {name}', { name }), icon: Pin, onSelect: change(pin) }];
  }
  return [
    pins[0] !== id && {
      label: t('Make default for {name}', { name }),
      icon: Star,
      onSelect: change(makeDefault),
    },
    { label: t('Unpin from {name}', { name }), icon: PinOff, onSelect: change(unpin) },
  ];
}

/** The menu of a row in the title bar picker. */
export const pickerMenu = (id: string): MenuEntry[] => [
  { label: t('Open'), icon: Pencil, onSelect: () => leavePicker(() => openItem(id)) },
  {
    label: t('Duplicate'),
    icon: CopyPlus,
    onSelect: () => leavePicker(() => void duplicateEnvironment(id)),
  },
  colorMenu(id),
  ...pinMenu(id),
];

/** Closes the picker first, otherwise focus returns to its button after something else opened. */
export function leavePicker(work: () => void): void {
  useEnvironmentsView.setState({ picking: false });
  work();
}

/** The menu of a row in the sidebar. */
export function menuFor(id: string): MenuEntry[] {
  const node = nodeOf(id);
  if (!node) return [];
  const open: MenuEntry[] = [
    { label: t('Open'), icon: Pencil, onSelect: () => openItem(id) },
    {
      label: t('Open to the side'),
      icon: PanelRight,
      onSelect: () => openItem(id, { beside: true }),
    },
  ];
  const reveal: MenuEntry = {
    label: t('Open containing folder'),
    icon: FolderOpen,
    onSelect: () => void revealFile(id),
  };
  if (id === GLOBALS) return [...open, ...itemMenu([node]), '-', reveal];
  const { environments } = useTree.getState();
  const index = environments.indexOf(id);
  return [
    activeEnvironment() === id
      ? { label: t('Stop using'), icon: CircleOff, onSelect: () => chooseEnvironment(null) }
      : { label: t('Use this environment'), icon: Check, onSelect: () => chooseEnvironment(id) },
    '-',
    ...open,
    ...itemMenu([node]),
    '-',
    {
      label: t('Rename'),
      icon: PencilLine,
      onSelect: () => useEnvironmentsView.setState({ renaming: id }),
    },
    { label: t('Duplicate'), icon: CopyPlus, onSelect: () => void duplicateEnvironment(id) },
    colorMenu(id),
    ...pinMenu(id),
    environments.length > 1 && {
      label: t('Compare environments'),
      icon: Columns3,
      onSelect: openCompare,
    },
    '-',
    {
      label: t('Move up'),
      icon: ArrowUp,
      disabled: index <= 0,
      onSelect: () => void shiftEnvironment(id, -1),
    },
    {
      label: t('Move down'),
      icon: ArrowDown,
      disabled: index >= environments.length - 1,
      onSelect: () => void shiftEnvironment(id, 1),
    },
    reveal,
    '-',
    { label: t('Delete'), icon: Trash2, danger: true, onSelect: () => void removeItems([id]) },
  ];
}
