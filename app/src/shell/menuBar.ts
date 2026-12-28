import { APP_NAME } from '@/brand/name';
import { t } from '@/i18n';
import { type MenuBarMenu, platform, type SystemItem } from '@/platform';
import { useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { useTabs } from '@/state/tabs';
import { isDialogOpen } from '@/ui/dialogs';
import { contributions, isUsable, type MenuName, runCommand } from './registry';
import { shortcutOf } from './shortcuts';

type Entries = MenuBarMenu['entries'];

/** Gõ chữ làm trạng thái đổi liên tục, nên chỉ xem lại menu sau mỗi quãng này. */
const DELAY = 150;

const system = (item: SystemItem, label: string) => ({ system: item, label });

const withLines = (...groups: Entries[]): Entries =>
  groups.filter((group) => group.length > 0).flatMap((group, at) => (at ? ['-', ...group] : group));

function commandsIn(menu: MenuName): Entries {
  const groups = new Map<number, Entries>();
  const commands = contributions('commands')
    .filter((command) => command.menu?.[0] === menu)
    .toSorted((a, b) => (a.menu?.[1] ?? 0) - (b.menu?.[1] ?? 0));
  for (const command of commands) {
    const group = Math.floor((command.menu?.[1] ?? 0) / 100);
    const entry = {
      id: command.id,
      label: command.title(),
      shortcut: shortcutOf(command) || undefined,
      enabled: isUsable(command),
      run: () => {
        if (command.inDialogs || !isDialogOpen()) runCommand(command.id);
      },
    };
    groups.set(group, [...(groups.get(group) ?? []), entry]);
  }
  return withLines(...groups.values());
}

function describe(): MenuBarMenu[] {
  return [
    {
      id: 'app',
      title: APP_NAME,
      entries: withLines(
        [system('About', t('About {app}'))],
        commandsIn('app'),
        [system('Services', t('Services'))],
        [
          system('Hide', t('Hide {app}')),
          system('HideOthers', t('Hide others')),
          system('ShowAll', t('Show all')),
        ],
        [system('Quit', t('Quit {app}'))],
      ),
    },
    { id: 'file', title: t('File'), entries: commandsIn('file') },
    {
      id: 'edit',
      title: t('Edit'),
      entries: withLines(
        [system('Undo', t('Undo')), system('Redo', t('Redo'))],
        [
          system('Cut', t('Cut')),
          system('Copy', t('Copy')),
          system('Paste', t('Paste')),
          system('SelectAll', t('Select all')),
        ],
      ),
    },
    { id: 'request', title: 'Request', entries: commandsIn('request') },
    {
      id: 'view',
      title: t('View'),
      entries: withLines(commandsIn('view'), [system('Fullscreen', t('Full screen'))]),
    },
    {
      id: 'window',
      title: t('Window'),
      entries: withLines(
        [system('Minimize', t('Minimize')), system('Zoom', t('Zoom'))],
        commandsIn('window'),
        [system('BringAllToFront', t('Bring all to front'))],
      ),
    },
    { id: 'help', title: t('Help'), entries: commandsIn('help') },
  ];
}

/** Giữ thanh menu khớp với phím tắt, ngôn ngữ và thứ đang mở. Trả về hàm ngừng. */
export function keepMenuBar(): () => void {
  let shown = '';
  let timer: ReturnType<typeof setTimeout> | undefined;
  const draw = () => {
    timer = undefined;
    const menus = describe();
    // Hàm không có mặt trong JSON, nên chỉ những gì nhìn thấy được mới làm menu vẽ lại.
    const look = JSON.stringify(menus);
    if (look === shown) return;
    shown = look;
    platform.setMenuBar(menus);
  };
  const later = () => {
    timer ??= setTimeout(draw, DELAY);
  };
  const stops = [useTabs, useDocs, useSends, useSettings, useSession].map((store) =>
    store.subscribe(later),
  );
  draw();
  return () => {
    clearTimeout(timer);
    for (const stop of stops) stop();
  };
}
