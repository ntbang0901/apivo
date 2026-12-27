import { ChevronRight, Layers2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { KnownWorkspace, TreeNode } from '@/engine/api';
import { t } from '@/i18n';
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
  /** Mở rồi gửi luôn được bằng phím. */
  sends?: boolean;
  shortcut?: string | undefined;
  preview?: Command['preview'];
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
  environment: () => t('Môi trường§một cái'),
  dataset: () => t('Dữ liệu'),
  mock: () => 'Mock',
  workspace: () => 'Workspace',
  command: () => t('Lệnh'),
  setting: () => t('Cài đặt'),
};

type Draft = Omit<Entry, 'text'>;
const entry = (draft: Draft): Entry => ({ ...draft, text: prepare(draft.title, draft.detail) });

/** Mọi thứ tìm được khi gõ chữ thường, theo thứ tự các nhóm. */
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
    action: t('Mở'),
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
    action: known.presence === 'missing' ? t('Tìm lại thư mục…') : t('Chuyển sang'),
    run: () => visit(known),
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
        preview: command.preview,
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
