import type { Kind, RunConfig, TreeNode } from '@/engine/api';
import { isItem, pathTo } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';

type Nodes = Record<string, TreeNode>;

/** Một request có thể chạy, cùng nhãn của nó và của mọi cấp chứa nó. */
export interface Candidate {
  node: TreeNode;
  /** ID của collection chứa nó. */
  root: string;
  /** Các folder từ ngoài vào trong, chưa kể collection. */
  folders: TreeNode[];
  tags: string[];
}

/** Mọi mục lá nằm trong những phần tử được chọn, theo thứ tự trong cây. */
function itemsIn(targets: string[], nodes: Nodes): Candidate[] {
  const wanted = new Set(targets);
  const roots = new Set(targets.flatMap((id) => pathTo(id, nodes)[0]?.id ?? []));
  const found: Candidate[] = [];
  const walk = (
    id: string,
    root: string,
    above: Candidate['folders'],
    tags: string[],
    inside: boolean,
  ) => {
    const node = nodes[id];
    if (!node) return;
    const isInside = inside || wanted.has(id);
    const all = node.tags.length ? [...tags, ...node.tags] : tags;
    if (isItem(node.kind)) {
      if (isInside) found.push({ node, root, folders: above, tags: all });
      return;
    }
    const folders = id === root ? above : [...above, node];
    for (const child of node.children) walk(child, root, folders, all, isInside);
  };
  for (const root of roots) walk(root, root, [], [], false);
  return found;
}

/** Mọi request nằm trong những phần tử được chọn, theo thứ tự trong cây. */
export const candidatesIn = (targets: string[], nodes: Nodes): Candidate[] =>
  itemsIn(targets, nodes).filter(({ node }) => node.kind === 'request');

/** Số mục theo từng loại mà chạy cả bộ sẽ bỏ qua, vì mới chỉ chạy được request HTTP. */
export function passedOver(targets: string[], nodes: Nodes, config: RunConfig): [Kind, number][] {
  const others = itemsIn(targets, nodes).filter(({ node }) => node.kind !== 'request');
  const counts = new Map<Kind, number>();
  for (const { node } of planOf(others, config)) {
    if (!config.skip.includes(node.id)) counts.set(node.kind, (counts.get(node.kind) ?? 0) + 1);
  }
  return [...counts];
}

/**
 * Request không có trong `order` đứng ngay sau request vốn đứng trước nó trong cây. Phải ra đúng như
 * `in_order` ở phần ruột.
 */
export function inOrder<T>(list: T[], order: string[], idOf: (item: T) => string): T[] {
  if (!order.length) return list;
  const places = new Map(order.map((id, index) => [id, index]));
  let last = -1;
  return list
    .map((item, index) => {
      const own = places.get(idOf(item));
      last = own ?? last;
      return { item, index, last, isNew: own === undefined };
    })
    .sort((a, b) => a.last - b.last || Number(a.isNew) - Number(b.isNew) || a.index - b.index)
    .map(({ item }) => item);
}

/** Từng collection chạy trọn rồi mới tới collection sau, nên thứ tự chỉ đổi trong một collection. */
export function planOf(candidates: Candidate[], { order, tags, skipTags }: RunConfig): Candidate[] {
  const has = (own: string[], wanted: string[]) => wanted.some((tag) => own.includes(tag));
  const roots = [...new Set(candidates.map(({ root }) => root))];
  return roots
    .flatMap((root) =>
      inOrder(
        candidates.filter((one) => one.root === root),
        order,
        ({ node }) => node.id,
      ),
    )
    .filter((one) => (!tags.length || has(one.tags, tags)) && !has(one.tags, skipTags));
}

export type Line =
  | { type: 'group'; key: string; id: string; names: string[]; ids: string[] }
  | { type: 'request'; key: string; candidate: Candidate; at: number; inside: boolean };

/** Mỗi đoạn liền nhau cùng folder đứng dưới một dòng tên folder. */
export function linesOf(plan: Candidate[], nodes: Nodes): Line[] {
  const hasRoots = new Set(plan.map(({ root }) => root)).size > 1;
  const lines: Line[] = [];
  let place = '';
  let ids: string[] = [];
  plan.forEach((candidate, at) => {
    const { node, root, folders } = candidate;
    const inner = folders.at(-1)?.id ?? (hasRoots ? root : '');
    if (inner !== place) {
      place = inner;
      ids = [];
      const names = folders.map(({ name }) => namedOr(name));
      if (hasRoots) names.unshift(namedOr(nodes[root]?.name));
      if (inner) lines.push({ type: 'group', key: `${inner} ${at}`, id: inner, names, ids });
    }
    ids.push(node.id);
    lines.push({ type: 'request', key: node.id, candidate, at, inside: inner !== '' });
  });
  return lines;
}

/** Thứ tự mới khi đưa `ids` tới đứng trước `before`, hoặc xuống cuối khi `before` trống. */
export function moved(all: string[], ids: string[], before: string | null): string[] {
  const rest = all.filter((id) => !ids.includes(id));
  const at = before === null ? rest.length : rest.indexOf(before);
  // Thả ngay lên một trong những dòng đang kéo thì không có gì đổi.
  if (at < 0) return all;
  return [...rest.slice(0, at), ...all.filter((id) => ids.includes(id)), ...rest.slice(at)];
}

/** Thêm hay bỏ các mục này trong một danh sách. */
export const toggled = (list: string[], items: string[], on: boolean) =>
  on ? [...new Set([...list, ...items])] : list.filter((one) => !items.includes(one));
