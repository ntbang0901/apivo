import { Filter, Search } from 'lucide-react';
import { t } from '@/i18n';
import type { Command } from '@/shell/registry';
import { reportKey } from '@/state/send';
import { useTabs } from '@/state/tabs';
import { openTool, shownBodies } from './state';

/** Tên của response trong tab đang mở, kể cả khi đó là một lần chạy collection. */
function shownKey(): string {
  const { active } = useTabs.getState();
  return active ? reportKey(active) : '';
}

const shownBody = () => shownBodies.get(shownKey());
const searchIn = (pane: HTMLElement) =>
  pane.querySelector<HTMLInputElement>('input[type="search"]');

/** Khung soạn khác đang nhận phím thì phím tắt này là của ô tìm trong khung đó. */
function isBusyElsewhere(pane: HTMLElement): boolean {
  const editor = document.activeElement?.closest('.cm-editor');
  return Boolean(editor && !pane.contains(editor));
}

export const bodyCommands: Command[] = [
  {
    id: 'response.find',
    title: () => t('Find in response'),
    shortcut: 'Mod+F',
    icon: Search,
    enabled: () => {
      const body = shownBody();
      if (!body || isBusyElsewhere(body.pane)) return false;
      return body.canFind || searchIn(body.pane) !== null;
    },
    menu: ['request', 400],
    run: () => {
      const body = shownBody();
      const id = shownKey();
      // Bảng và danh sách sự kiện có sẵn ô tìm của mình.
      if (body?.canFind) openTool(id, 'findOpen');
      else if (body) searchIn(body.pane)?.focus();
    },
  },
  {
    id: 'response.filter',
    title: () => t('Filter response'),
    shortcut: 'Mod+Alt+F',
    icon: Filter,
    enabled: () => shownBody()?.canFilter ?? false,
    menu: ['request', 410],
    run: () => {
      openTool(shownKey(), 'filterOpen');
    },
  },
];
