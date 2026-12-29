import { ArrowUpFromLine } from 'lucide-react';
import { t } from '@/i18n';
import type { MenuAction, MenuEntry } from '@/ui/Menu';
import { type Creator, contributions, findCommand } from './registry';
import { shortcutOf } from './shortcuts';

function entryOf({ title, icon, keywords, command, run }: Creator): MenuAction {
  const known = command ? findCommand(command) : undefined;
  return {
    label: title(),
    icon,
    keywords,
    shortcut: known && shortcutOf(known),
    onSelect: () => void run(),
  };
}

/** Everything that can be created, one row each. */
export const creatorEntries = (): MenuEntry[] => contributions('creators').map(entryOf);

/** As above but with request kinds grouped into one, keeping the list short and readable. */
export function groupedCreators(): MenuEntry[] {
  const all = contributions('creators');
  const items = all.flatMap((creator) => {
    const { requestKind: label, keywords = '' } = creator;
    return label ? [{ ...entryOf(creator), label, keywords: `request ${keywords}` }] : [];
  });
  if (items.length < 2) return all.map(entryOf);
  return [
    { label: 'Request', icon: ArrowUpFromLine, items },
    ...all.filter(({ requestKind }) => !requestKind).map(entryOf),
  ];
}

export const creatorSearch = () => ({
  placeholder: t('Search…'),
  nothing: t('No matches'),
});
