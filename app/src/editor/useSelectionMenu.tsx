import { type MouseEvent, type ReactNode, useState } from 'react';
import { MenuAt, type MenuEntry, type Point } from '@/ui/Menu';
import type { FocusedText } from './focused';
import { selectionMenu } from './selectionMenu';

/** The context menu of an input. With no text selected the system menu shows. */
export function useSelectionMenu(read: () => FocusedText | null): {
  openMenu: (event: MouseEvent) => void;
  menu: ReactNode;
} {
  const [opened, setOpened] = useState<{ at: Point; items: MenuEntry[] } | null>(null);
  const openMenu = (event: MouseEvent) => {
    const field = read();
    if (!field?.selected()) return;
    event.preventDefault();
    // An input in a table has its own menu for the whole row.
    event.stopPropagation();
    setOpened({ at: { x: event.clientX, y: event.clientY }, items: selectionMenu(field) });
  };
  return { openMenu, menu: opened && <MenuAt {...opened} onClose={() => setOpened(null)} /> };
}
