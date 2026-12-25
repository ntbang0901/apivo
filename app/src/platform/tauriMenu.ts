import { listen } from '@tauri-apps/api/event';
import { Menu, Submenu } from '@tauri-apps/api/menu';
import type { MenuBarMenu } from '.';

type Entry = MenuBarMenu['entries'][number];

/** Việc của từng mục, theo ID. Menu được dựng lại nhiều lần nhưng chỉ có một chỗ nghe. */
let actions = new Map<string, () => void>();
let queue: Promise<unknown> = listen<string>('menu', ({ payload }) => actions.get(payload)?.());

/** Dựng lần lượt, để bản sau cùng luôn là bản được dùng. */
export function showMenuBar(menus: MenuBarMenu[]): void {
  // Menu hỏng thì phím tắt và bảng lệnh vẫn còn, nên không làm phiền người dùng.
  queue = queue.then(() => replace(menus)).catch(() => {});
}

async function replace(menus: MenuBarMenu[]): Promise<void> {
  const parts = await Promise.all(
    menus.map(({ id, title, entries }) =>
      Submenu.new({ id, text: title, items: entries.map(toItem) }),
    ),
  );
  const menu = await Menu.new({ items: parts });
  const entries = menus.flatMap((menu) => menu.entries);
  actions = new Map(
    entries.flatMap((entry) =>
      typeof entry === 'object' && 'run' in entry ? [[entry.id, entry.run]] : [],
    ),
  );
  await menu.setAsAppMenu();
  await parts.find(({ id }) => id === 'window')?.setAsWindowsMenuForNSApp();
  await parts.find(({ id }) => id === 'help')?.setAsHelpMenuForNSApp();
  // Chỉ thả tay cầm bên JavaScript; menu vẫn do cửa sổ giữ.
  await Promise.all([menu, ...parts].map((part) => part.close()));
}

function toItem(entry: Entry) {
  if (entry === '-') return { item: 'Separator' as const };
  if ('system' in entry) {
    const { system, label } = entry;
    return { text: label, item: system === 'About' ? { About: null } : system };
  }
  const { id, label, shortcut, enabled } = entry;
  const keys = shortcut?.replace('Mod', 'CmdOrCtrl');
  return { id, text: label, enabled, ...(keys ? { accelerator: keys } : {}) };
}
