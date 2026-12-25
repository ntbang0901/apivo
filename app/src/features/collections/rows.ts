import type { ExampleNode, Spot, TreeNode } from '@/engine/api';
import { fold } from '@/search/match';

type Nodes = Record<string, TreeNode>;

/** Một dòng trong cây. */
export interface Row {
  key: string;
  node: TreeNode;
  /** Có khi dòng này là một mẫu của request `node`. */
  example: ExampleNode | null;
  /** Dòng nhắc trong một thư mục trống. */
  empty: boolean;
  depth: number;
  /** `null` khi không mở ra được. */
  open: boolean | null;
}

export type DropSide = 'before' | 'after' | 'inside';

const isGroup = ({ kind }: TreeNode) => kind === 'collection' || kind === 'folder';

const folded = new WeakMap<object, string>();

/** Chữ dùng để lọc. Nhớ lại vì mỗi lần gõ một phím là lọc cả cây. */
function searchText(item: TreeNode | ExampleNode): string {
  const known = folded.get(item);
  if (known !== undefined) return known;
  const words =
    'kind' in item ? [item.name, item.method, item.url, ...item.tags] : [item.name, item.status];
  const text = fold(words.join(' '));
  folded.set(item, text);
  return text;
}

/** Các dòng đang thấy, từ trên xuống. Khi lọc, những cấp chứa kết quả tự mở ra. */
export function visibleRows(
  roots: string[],
  nodes: Nodes,
  isOpen: (id: string) => boolean,
  query: string,
): Row[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  const matches = (item: TreeNode | ExampleNode) =>
    words.every((word) => searchText(item).includes(word));
  const childrenOf = (node: TreeNode) =>
    node.children.map((id) => nodes[id]).filter((child) => child !== undefined);
  const holdsMatch = (node: TreeNode): boolean =>
    node.examples.some(matches) ||
    childrenOf(node).some((child) => matches(child) || holdsMatch(child));

  const rows: Row[] = [];
  const add = (node: TreeNode, depth: number, insideMatch: boolean) => {
    const isMatch = insideMatch || matches(node);
    const isForced = words.length > 0 && holdsMatch(node);
    if (!isMatch && !isForced) return;
    const canOpen = isGroup(node) || node.examples.length > 0;
    const open = isForced || isOpen(node.id);
    const own = { node, example: null, empty: false };
    rows.push({ ...own, key: node.id, depth, open: canOpen ? open : null });
    if (!canOpen || !open) return;
    for (const child of childrenOf(node)) add(child, depth + 1, isMatch);
    for (const example of node.examples) {
      if (!isMatch && !matches(example)) continue;
      rows.push({
        ...own,
        key: `${node.id}/${example.id}`,
        example,
        depth: depth + 1,
        open: null,
      });
    }
    if (isGroup(node) && !node.children.length && !words.length) {
      rows.push({ ...own, key: `${node.id}/`, empty: true, depth: depth + 1, open: null });
    }
  };
  for (const id of roots) if (nodes[id]) add(nodes[id], 0, false);
  return rows;
}

function isWithin(id: string | null, container: string, nodes: Nodes): boolean {
  for (let at = id; at; at = nodes[at]?.parent ?? null) if (at === container) return true;
  return false;
}

/** Chỗ mà các phần tử đang kéo sẽ tới. `null` khi không thả được ở đây. */
export function dropSpot(
  target: Row,
  side: DropSide,
  moving: string[],
  nodes: Nodes,
  roots: string[],
): Spot | null {
  const { node } = target;
  if (target.example || moving.some((id) => isWithin(node.id, id, nodes))) return null;
  const areRoots = moving.map((id) => nodes[id]?.kind === 'collection');
  if (areRoots.some(Boolean)) {
    if (!areRoots.every(Boolean) || node.kind !== 'collection' || side === 'inside') return null;
    return { index: roots.indexOf(node.id) + (side === 'after' ? 1 : 0) };
  }
  if (target.empty || side === 'inside') return isGroup(node) ? { parent: node.id } : null;
  if (side === 'after' && isGroup(node) && target.open) return { parent: node.id, index: 0 };
  const siblings = node.parent ? nodes[node.parent]?.children : undefined;
  if (!node.parent || !siblings) return null;
  return { parent: node.parent, index: siblings.indexOf(node.id) + (side === 'after' ? 1 : 0) };
}
