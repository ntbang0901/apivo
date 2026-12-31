import type { ChatItem, ChatItemKind, Command } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { activeItem } from '@/state/tabs';
import { isItem, useTree } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';

export interface Choice {
  key: string;
  label: string;
  hint: string;
  /** What choosing it attaches, or the command it types. */
  item?: ChatItem;
  command?: Command;
}

/** More than this is narrowed by typing, not by scrolling. */
const MOST = 50;

export const kindWords = (kind: ChatItemKind): string =>
  ({
    request: t('Request'),
    folder: t('Folder'),
    collection: t('Collection'),
    environment: t('Environment'),
    send: t('Send§result'),
    run: t('Run§result'),
    conflict: t('Conflict§sync'),
  })[kind];

export function itemOfNode(id: string): ChatItem | null {
  const node = useTree.getState().nodes[id];
  if (!node) return null;
  const kind = isItem(node.kind) ? 'request' : node.kind;
  if (kind !== 'request' && kind !== 'folder' && kind !== 'collection' && kind !== 'environment') {
    return null;
  }
  return { kind, id, name: namedOr(node.name) };
}

/** The request being looked at, which goes along unless put away. */
export function openRequest(): ChatItem | null {
  const item = itemOfNode(activeItem() ?? '');
  return item?.kind === 'request' ? item : null;
}

const choice = (item: ChatItem, hint = kindWords(item.kind)): Choice => ({
  key: `${item.kind}:${item.id}`,
  label: item.name,
  hint,
  item,
});

/** What can be attached: the open item first, then the tree, then what was sent and run lately. */
export async function attachable(): Promise<Choice[]> {
  const { nodes, environments } = useTree.getState();
  const open = itemOfNode(activeItem() ?? '');
  const tree = [...Object.keys(nodes), ...environments]
    .filter((id) => id !== open?.id)
    .flatMap((id) => itemOfNode(id) ?? []);
  const [sends, runs] = await Promise.all([
    call('history.list', { limit: 15 }).catch(() => []),
    call('run.list').catch(() => []),
  ]);
  const past: Choice[] = [
    ...sends.map((one) =>
      choice({
        kind: 'send',
        id: `send:${one.id}`,
        name: [one.method, one.name || one.url, one.status].filter(Boolean).join(' '),
      }),
    ),
    ...runs.slice(0, 10).map((one) => choice({ kind: 'run', id: `run:${one.id}`, name: one.name })),
  ];
  const unique = new Map(
    [
      ...(open ? [choice(open, t('Open now'))] : []),
      ...tree.map((item) => choice(item)),
      ...past,
    ].map((one) => [one.key, one]),
  );
  return [...unique.values()];
}

export const commandChoices = (commands: Command[]): Choice[] =>
  commands.map((command) => ({
    key: command.name,
    label: `/${command.name}`,
    hint: command.description,
    command,
  }));

export function narrowed(all: Choice[], query: string): Choice[] {
  if (!query) return all.slice(0, MOST);
  return all
    .map((one) => ({ one, rank: score(query, one.label, one.hint) }))
    .filter(({ rank }) => rank > 0)
    .sort((a, b) => b.rank - a.rank)
    .slice(0, MOST)
    .map(({ one }) => one);
}

/** The word being typed after `@`, or the command being typed at the very start. */
export function typing(text: string, caret: number): { sign: '@' | '/'; query: string } | null {
  const before = text.slice(0, caret);
  const command = /^\/([^\s/]*)$/.exec(before);
  if (command) return { sign: '/', query: command[1] ?? '' };
  const mention = /(?:^|\s)@([^\s@]{0,40})$/.exec(before);
  return mention ? { sign: '@', query: mention[1] ?? '' } : null;
}
