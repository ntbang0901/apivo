import { GitCompare } from 'lucide-react';
import type { HistoryEntry, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { useSends } from '@/state/send';
import { nodeOf } from '@/state/tree';
import type { MenuAction, MenuEntry } from '@/ui/Menu';
import { shownExample } from '../show';
import { ANY, type Choice, openCompare, sentOf } from './sides';

export function responseCompare(id: string, { response }: SendReport): MenuEntry[] {
  if (!response || shownExample(id)) return [];
  return [
    {
      label: t('Compare with…'),
      icon: GitCompare,
      onSelect: () => openCompare(id, { left: null, right: { type: 'shown' } }),
    },
  ];
}

export function exampleCompare(request: string, ids: string[]): MenuEntry[] {
  const [first, second, ...rest] = ids.map((id): Choice => ({ type: 'example', id }));
  if (!first || rest.length) return [];
  return [
    {
      label: second ? t('Compare the two examples') : t('Compare with…'),
      icon: GitCompare,
      onSelect: () => openCompare(request, { left: first, right: second ?? null }),
    },
  ];
}

/** A deleted request or discarded draft has no pane left to open. */
const isKnown = (item: string | null) => Boolean(nodeOf(item) ?? docOf(item ?? ''));

/** Two sends compare with each other. One compares with the response shown for the same request. */
export function sendsCompare(sends: HistoryEntry[]): MenuAction[] {
  const usable = sends.filter(({ status }) => status !== null).toSorted((a, b) => a.at - b.at);
  const [older, newer, ...rest] = usable;
  if (!older || rest.length || usable.length < sends.length) return [];
  const choice = (send: HistoryEntry): Choice => ({ type: 'sent', sent: sentOf(send) });
  if (newer) {
    const isOne = older.item === newer.item && isKnown(older.item);
    const id = isOne ? (older.item ?? ANY) : ANY;
    return [
      {
        label: t('Compare two responses'),
        icon: GitCompare,
        onSelect: () => openCompare(id, { left: choice(older), right: choice(newer) }),
      },
    ];
  }
  const { item } = older;
  const shown = item ? useSends.getState().reports[item] : undefined;
  if (!item || !shown?.response || shown.history === older.id || shownExample(item)) return [];
  return [
    {
      label: t('Compare with the response on screen'),
      icon: GitCompare,
      onSelect: () => openCompare(item, { left: choice(older), right: { type: 'shown' } }),
    },
  ];
}
