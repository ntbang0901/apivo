import type { ExampleNode, TreeNode } from '@/engine/api';
import { fold } from '@/search/match';
import { kindLabel } from '@/shell/kinds';
import { isItem } from '@/state/tree';

export interface Filter {
  query: string;
  methods: string[];
  tags: string[];
  /** Chỉ những phần tử còn chữ chưa lưu. */
  unsaved: boolean;
  /** Chỉ những collection có sao. */
  starred: boolean;
}

export const NO_FILTER: Filter = {
  query: '',
  methods: [],
  tags: [],
  unsaved: false,
  starred: false,
};

/** Số điều kiện đang chọn, không tính chữ đang gõ. */
export const countChosen = ({ methods, tags, unsaved, starred }: Filter): number =>
  methods.length + tags.length + (unsaved ? 1 : 0) + (starred ? 1 : 0);

export const isFiltering = (filter: Filter): boolean =>
  filter.query.trim() !== '' || countChosen(filter) > 0;

/** Method của request, nhãn của loại mục khác. Collection và folder thì không có. */
export const methodOf = ({ method, kind }: TreeNode): string | null =>
  method ?? (isItem(kind) ? kindLabel(kind) : null);

const folded = new WeakMap<object, string>();

/** Chữ dùng để lọc. Nhớ lại vì mỗi lần gõ một phím là lọc cả cây. */
function searchText(item: TreeNode | ExampleNode): string {
  const known = folded.get(item);
  if (known !== undefined) return known;
  const words =
    'kind' in item ? [item.name, methodOf(item), item.url, ...item.tags] : [item.name, item.status];
  const text = fold(words.join(' '));
  folded.set(item, text);
  return text;
}

/** Phần còn phải tìm, sau khi trừ đi những gì các cấp trên đã khớp. */
interface Wanted {
  words: string[];
  tag: boolean;
}

interface Found {
  shown: boolean;
  /** Tự nó khớp, không phải chỉ nhờ cấp trên khớp. */
  direct: boolean;
}

export function matcher({ filter, unsaved }: { filter: Filter; unsaved: Set<string> }) {
  const { query, methods, tags } = filter;
  const top: Wanted = { words: fold(query).split(/\s+/).filter(Boolean), tag: tags.length > 0 };
  const missing = (words: string[], item: TreeNode | ExampleNode) =>
    words.length ? words.filter((word) => !searchText(item).includes(word)) : words;

  const item = (node: TreeNode, above: Wanted): Found & { pass: Wanted } => {
    const words = missing(above.words, node);
    const tagged = above.tag && node.tags.some((tag) => tags.includes(tag));
    const pass = { words, tag: above.tag && !tagged };
    const byMethod = methods.length > 0 && methods.includes(methodOf(node) ?? '');
    const isOwn = (!methods.length || byMethod) && (!filter.unsaved || unsaved.has(node.id));
    const shown = isOwn && !words.length && !pass.tag;
    const helps = words.length < above.words.length || tagged || byMethod || filter.unsaved;
    return { shown, direct: shown && helps, pass };
  };

  return {
    top,
    item,
    /** Method, nhãn và chữ chưa lưu là của cả request, nên ví dụ chỉ hiện khi request qua được. */
    example(example: ExampleNode, { shown, pass }: ReturnType<typeof item>): Found {
      if (shown) return { shown, direct: false };
      if (methods.length || filter.unsaved || pass.tag) return { shown: false, direct: false };
      const found = missing(pass.words, example).length === 0;
      return { shown: found, direct: found };
    },
    draft(node: TreeNode): boolean {
      const isWanted = !methods.length || methods.includes(methodOf(node) ?? '');
      const isTagged = !tags.length || node.tags.some((tag) => tags.includes(tag));
      return isWanted && isTagged && !missing(top.words, node).length;
    },
  };
}
