import { type MouseEvent, type ReactNode, useState } from 'react';
import { MenuAt, type MenuEntry, type Point } from '@/ui/Menu';
import type { FocusedText } from './focused';
import { selectionMenu } from './selectionMenu';

/** Menu chuột phải của một ô nhập. Không chọn chữ nào thì để menu của hệ điều hành hiện ra. */
export function useSelectionMenu(read: () => FocusedText | null): {
  openMenu: (event: MouseEvent) => void;
  menu: ReactNode;
} {
  const [opened, setOpened] = useState<{ at: Point; items: MenuEntry[] } | null>(null);
  const openMenu = (event: MouseEvent) => {
    const field = read();
    if (!field?.selected()) return;
    event.preventDefault();
    // Ô nhập nằm trong bảng có menu riêng cho cả dòng.
    event.stopPropagation();
    setOpened({ at: { x: event.clientX, y: event.clientY }, items: selectionMenu(field) });
  };
  return { openMenu, menu: opened && <MenuAt {...opened} onClose={() => setOpened(null)} /> };
}
