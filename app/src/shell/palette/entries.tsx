import { ChevronRight, Layers2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { KnownWorkspace, TreeNode } from '@/engine/api';
import { saidIn, t } from '@/i18n';
import { type Prepared, prepare } from '@/search/match';
import { useSession } from '@/state/session';
import { openSettings } from '@/state/settingsPage';
import { openItem } from '@/state/tabs';
import { GLOBALS, isItem, nameOf, pathTo, useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';
import { inUse, useKnown } from '@/state/workspaces';
import { ItemIcon } from '../ItemIcon';
import { type Command, contributions, isUsable } from '../registry';
import { shortcutOf } from '../shortcuts';
import { WorkspaceMark } from '../WorkspaceMark';
import { troubleOf, visit } from '../workspaceActions';
import { pathOf } from './address';

/** One selectable row of the command palette. */
export interface Entry {
  key: string;
  kind: keyof typeof GROUPS | 'typed';
  title: string;
  detail: string;
  picture: () => ReactNode;
  /** What Enter does, shown at the foot of the palette. */
  action: string;
  /** Without it the row is read only and cannot be selected. */
  run?: () => unknown;
  /** The tree ID, when it can open in the side group. */
  item?: string;
  /** Can be opened and sent by key. */
  sends?: boolean;
  shortcut?: string | undefined;
  preview?: Command['preview'];
  /** In use, for example the current environment. */
  active?: boolean;
  text: Prepared;
  /** Words that find the row without being on it, such as its English name while the app is in Vietnamese. */
  also?: Prepared;
  /** The request's API path, for searching with `/`. */
  path?: string;
  tags?: string[];
}

export const GROUPS = {
  recent: () => t('Recent'),
  request: () => t('Requests'),
  container: () => t('Collections and folders'),
  environment: () => t('Environments'),
  dataset: () => t('Data'),
  mock: () => t('Mocks'),
  workspace: () => t('Workspaces'),
  command: () => t('Commands'),
  setting: () => t('Settings'),
};

type Draft = Omit<Entry, 'text' | 'also'>;
const entry = (draft: Draft, also = ''): Entry => ({
  ...draft,
  text: prepare(draft.title, draft.detail),
  ...(also.trim() && also !== draft.title ? { also: prepare(also) } : {}),
});

/** Everything found when typing plain text, in group order. */
export function allEntries(): Entry[] {
  const { nodes, collections, datasets } = useTree.getState();
  const inTree = collections.flatMap((id) => under(id, nodes));
  const { workspace } = useSession.getState();
  const others = inUse(useKnown.getState().list).filter(({ id }) => id !== workspace?.id);
  return [
    ...inTree.filter(({ kind }) => isItem(kind)),
    ...inTree.filter(({ kind }) => !isItem(kind)),
    ...everyEnvironment(),
    ...datasets.flatMap((id) => nodes[id] ?? []),
    ...everyMock(),
  ]
    .map((node) => itemEntry(node, nodes))
    .concat(others.map(workspaceEntry), commandEntries());
}

function everyEnvironment(): TreeNode[] {
  const { nodes, environments } = useTree.getState();
  return [...new Set([...environments, GLOBALS])].flatMap((id) => nodes[id] ?? []);
}

function everyMock(): TreeNode[] {
  const { nodes, mocks } = useTree.getState();
  return mocks.flatMap((id) => nodes[id] ?? []);
}

function under(id: string, nodes: Record<string, TreeNode>): TreeNode[] {
  const list: TreeNode[] = [];
  const visit = (id: string) => {
    const node = nodes[id];
    if (!node) return;
    list.push(node);
    node.children.forEach(visit);
  };
  visit(id);
  return list;
}

const KINDS = {
  request: 'request',
  websocket: 'request',
  grpc: 'request',
  collection: 'container',
  folder: 'container',
  environment: 'environment',
  dataset: 'dataset',
  mock: 'mock',
} as const;

function itemEntry(node: TreeNode, nodes: Record<string, TreeNode>): Entry {
  const parents = pathTo(node.id, nodes).slice(0, -1);
  return entry({
    key: node.id,
    kind: KINDS[node.kind],
    title: nameOf(node),
    detail: [...parents.map(nameOf), node.url].filter(Boolean).join(' › '),
    picture: () => <ItemIcon node={node} column />,
    action: t('Open'),
    run: () => openItem(node.id),
    item: node.id,
    sends: node.kind === 'request',
    tags: node.tags,
    ...(node.url === null ? {} : { path: pathOf(node.url) }),
  });
}

function workspaceEntry(known: KnownWorkspace): Entry {
  const { id, name, path, look } = known;
  return entry({
    key: `workspace ${id}`,
    kind: 'workspace',
    title: name,
    detail: [troubleOf(known), path].filter(Boolean).join(' · '),
    picture: () => <WorkspaceMark name={name} look={look} />,
    action: known.presence === 'missing' ? t('Locate folder…') : t('Switch to it'),
    run: () => visit(known),
  });
}

/** Commands, then settings pages with each row inside. */
export function commandEntries(): Entry[] {
  const commands = contributions('commands')
    .filter((command) => !command.hidden && isUsable(command))
    .map((command) => {
      const Icon = command.icon ?? ChevronRight;
      const draft: Draft = {
        key: command.id,
        kind: 'command',
        title: command.title(),
        detail: '',
        picture: () => <Icon size={14} aria-hidden />,
        action: t('Run'),
        shortcut: shortcutOf(command),
        preview: command.preview,
        run: command.run,
      };
      return entry(draft, saidIn('en', command.title));
    });
  const settings = contributions('settings').flatMap(({ id, title, icon: Icon, rows, words }) => {
    const page = title();
    const picture = () => <Icon size={14} aria-hidden />;
    const one = (key: string, title: string, detail: string, also: string, row?: string) =>
      entry(
        {
          key,
          kind: 'setting',
          title,
          detail,
          picture,
          action: t('Open'),
          run: () => openSettings(id, row),
        },
        also,
      );
    const english = saidIn('en', () => rows?.() ?? []);
    return [
      one(`settings.${id}`, page, t('Settings'), saidIn('en', title)),
      ...(rows?.() ?? []).map((row, at) => {
        const also = `${english[at] ?? ''} ${words?.(row) ?? ''}`.trim();
        return one(`settings.${id}.${row}`, row, `${t('Settings')} › ${page}`, also, row);
      }),
    ];
  });
  return [...commands, ...settings];
}

/** Choosing an environment to use, as opposed to opening it to edit. */
export function environmentEntries(): Entry[] {
  const active = activeEnvironment();
  const one = (id: string | null, title: string, picture: Entry['picture']) =>
    entry({
      key: `use ${id ?? ''}`,
      kind: 'environment',
      title,
      detail: id === active ? t('In use') : '',
      active: id === active,
      picture,
      action: t('Use this environment'),
      run: () => chooseEnvironment(id),
    });
  return [
    ...everyEnvironment()
      .filter(({ id }) => id !== GLOBALS)
      .map((node) => one(node.id, node.name, () => <ItemIcon node={node} column />)),
    one(null, t('No environment'), () => <Layers2 size={14} aria-hidden />),
  ];
}
