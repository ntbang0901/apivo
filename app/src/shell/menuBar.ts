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
      title: 's1post',
      entries: withLines(
        [system('About', t('Giới thiệu về s1post'))],
        commandsIn('app'),
        [system('Services', t('Dịch vụ§menu của macOS'))],
        [
          system('Hide', t('Ẩn s1post')),
          system('HideOthers', t('Ẩn các app khác')),
          system('ShowAll', t('Hiện tất cả')),
        ],
        [
          {
            id: 'quit',
            label: t('Thoát s1post'),
            shortcut: 'Mod+Q',
            enabled: true,
            run: () => platform.quit(),
          },
        ],
      ),
    },
    { id: 'file', title: t('Tệp'), entries: commandsIn('file') },
    {
      id: 'edit',
      title: t('Sửa'),
      entries: withLines(
        [system('Undo', t('Hoàn tác')), system('Redo', t('Làm lại'))],
        [
          system('Cut', t('Cắt')),
          system('Copy', t('Sao chép')),
          system('Paste', t('Dán')),
          system('SelectAll', t('Chọn tất cả')),
        ],
      ),
    },
    { id: 'request', title: 'Request', entries: commandsIn('request') },
    {
      id: 'view',
      title: t('Xem'),
      entries: withLines(commandsIn('view'), [system('Fullscreen', t('Toàn màn hình'))]),
    },
    {
      id: 'window',
      title: t('Cửa sổ'),
      entries: withLines(
        [system('Minimize', t('Thu cửa sổ vào Dock')), system('Zoom', t('Thu phóng cửa sổ'))],
        commandsIn('window'),
        [system('BringAllToFront', t('Đưa tất cả ra trước'))],
      ),
    },
    { id: 'help', title: t('Trợ giúp'), entries: commandsIn('help') },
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
