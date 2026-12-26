import { ChevronRight, FolderKanban, Layers2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { RecentWorkspace, TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { type Prepared, prepare } from '@/search/match';
import { openWorkspace, useSession } from '@/state/session';
import { openSettings } from '@/state/settingsPage';
import { openItem } from '@/state/tabs';
import { GLOBALS, nameOf, pathTo, useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';
import { ItemIcon } from '../ItemIcon';
import { contributions, isUsable } from '../registry';
import { shortcutOf } from '../shortcuts';
import { pathOf } from './address';

/** Một dòng chọn được của bảng lệnh. */
export interface Entry {
  key: string;
  kind: keyof typeof GROUPS | 'typed';
  title: string;
  detail: string;
  picture: () => ReactNode;
  /** Việc mà Enter làm, hiện ở chân bảng. */
  action: string;
  /** Thiếu thì dòng chỉ để đọc, không chọn được. */
  run?: () => unknown;
  /** ID trong cây, khi mở được sang khung bên cạnh. */
  item?: string;
  shortcut?: string | undefined;
  /** Đang được dùng, ví dụ môi trường hiện tại. */
  active?: boolean;
  text: Prepared;
  /** Đường dẫn API của request, để tìm bằng dấu `/`. */
  path?: string;
  tags?: string[];
}

export const GROUPS = {
  recent: () => t('Gần đây'),
  request: () => 'Request',
  container: () => t('Collection và folder'),
  environment: () => t('Môi trường'),
  workspace: () => 'Workspace',
  command: () => t('Lệnh'),
  setting: () => t('Cài đặt'),
};

type Draft = Omit<Entry, 'text'>;
const entry = (draft: Draft): Entry => ({ ...draft, text: prepare(draft.title, draft.detail) });

/** Mọi thứ tìm được khi gõ chữ thường, theo thứ tự các nhóm. */
export function allEntries(): Entry[] {
  const { nodes, collections } = useTree.getState();
  const inTree = collections.flatMap((id) => under(id, nodes));
  const { recent, workspace } = useSession.getState();
  return [
    ...inTree.filter(({ kind }) => kind === 'request'),
    ...inTree.filter(({ kind }) => kind !== 'request'),
    ...everyEnvironment(),
  ]
    .map((node) => itemEntry(node, nodes))
    .concat(recent.filter(({ id }) => id !== workspace?.id).map(workspaceEntry), commandEntries());
}

function everyEnvironment(): TreeNode[] {
  const { nodes, environments } = useTree.getState();
  return [...new Set([...environments, GLOBALS])].flatMap((id) => nodes[id] ?? []);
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
  collection: 'container',
  folder: 'container',
  environment: 'environment',
} as const;

function itemEntry(node: TreeNode, nodes: Record<string, TreeNode>): Entry {
  const parents = pathTo(node.id, nodes).slice(0, -1);
  return entry({
    key: node.id,
    kind: KINDS[node.kind],
    title: nameOf(node) || t('Chưa đặt tên'),
    detail: [...parents.map(({ name }) => name), node.url].filter(Boolean).join(' › '),
    picture: () => <ItemIcon node={node} column />,
    action: t('Mở'),
    run: () => openItem(node.id),
    item: node.id,
    tags: node.tags,
    ...(node.url === null ? {} : { path: pathOf(node.url) }),
  });
}

function workspaceEntry({ path, name }: RecentWorkspace): Entry {
  return entry({
    key: `workspace ${path}`,
    kind: 'workspace',
    title: name,
    detail: path,
    picture: () => <FolderKanban size={14} aria-hidden />,
    action: t('Chuyển sang'),
    run: () => openWorkspace(path),
  });
}

/** Các lệnh, rồi tới các trang cài đặt cùng từng dòng bên trong. */
export function commandEntries(): Entry[] {
  const commands = contributions('commands')
    .filter((command) => !command.hidden && isUsable(command))
    .map((command) => {
      const Icon = command.icon ?? ChevronRight;
      return entry({
        key: command.id,
        kind: 'command',
        title: command.title(),
        detail: '',
        picture: () => <Icon size={14} aria-hidden />,
        action: t('Chạy'),
        shortcut: shortcutOf(command),
        run: command.run,
      });
    });
  const settings = contributions('settings').flatMap(({ id, title, icon: Icon, rows }) => {
    const page = title();
    const picture = () => <Icon size={14} aria-hidden />;
    const one = (key: string, title: string, detail: string, row?: string) =>
      entry({
        key,
        kind: 'setting',
        title,
        detail,
        picture,
        action: t('Mở'),
        run: () => openSettings(id, row),
      });
    return [
      one(`settings.${id}`, page, t('Cài đặt')),
      ...(rows?.() ?? []).map((row) =>
        one(`settings.${id}.${row}`, row, `${t('Cài đặt')} › ${page}`, row),
      ),
    ];
  });
  return [...commands, ...settings];
}

/** Chọn môi trường để dùng, khác với mở môi trường ra sửa. */
export function environmentEntries(): Entry[] {
  const active = activeEnvironment();
  const one = (id: string | null, title: string, picture: Entry['picture']) =>
    entry({
      key: `use ${id ?? ''}`,
      kind: 'environment',
      title,
      detail: id === active ? t('Đang dùng') : '',
      active: id === active,
      picture,
      action: t('Dùng môi trường này'),
      run: () => chooseEnvironment(id),
    });
  return [
    ...everyEnvironment()
      .filter(({ id }) => id !== GLOBALS)
      .map((node) => one(node.id, node.name, () => <ItemIcon node={node} column />)),
    one(null, t('Không dùng môi trường'), () => <Layers2 size={14} aria-hidden />),
  ];
}
