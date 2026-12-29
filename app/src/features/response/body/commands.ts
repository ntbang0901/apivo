import { Filter, Search } from 'lucide-react';
import { t } from '@/i18n';
import type { Command } from '@/shell/registry';
import { reportKey } from '@/state/send';
import { useTabs } from '@/state/tabs';
import { openTool, shownBodies } from './state';

/** The name of the response in the open tab, even when it is a collection run. */
function shownKey(): string {
  const { active } = useTabs.getState();
  return active ? reportKey(active) : '';
}

const shownBody = () => shownBodies.get(shownKey());
const searchIn = (pane: HTMLElement) =>
  pane.querySelector<HTMLInputElement>('input[type="search"]');

/** Another editor has the keyboard, so this shortcut belongs to its find box. */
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
      // Tables and event lists have their own find boxes.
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
