import type { Doc, ExampleDoc, TreeNode } from '@/engine/api';
import { docOf, editDoc, type OpenDoc, openDoc, useDocs } from './docs';
import type { TabData } from './tabs';
import { useTree } from './tree';

export const EXAMPLE = 'example';

/** Danh sách ví dụ này do chính request giữ, không phải lấy từ bản gốc mà nó theo. */
const isOwn = (doc: Doc): doc is Extract<Doc, { kind: 'request' }> =>
  doc.kind === 'request' && (!doc.link || doc.link.own.includes('examples'));

export const examplesIn = (open: OpenDoc | undefined): ExampleDoc[] =>
  open?.doc.kind === 'request' ? open.doc.examples : [];

/**
 * Request chứa ví dụ này. Request theo một bản gốc hiện ra cùng những ví dụ đó, nhưng nơi sửa chúng là
 * bản gốc.
 */
export function ownerOf(example: string): string | null {
  const isIt = ({ id }: { id: string }) => id === example;
  const open = Object.values(useDocs.getState().docs).find(
    ({ doc }) => isOwn(doc) && doc.examples.some(isIt),
  );
  if (open) return open.id;
  return holdersIn(useTree.getState().nodes).get(example) ?? null;
}

/** Tính một lần cho mỗi bản của cây, vì `ownerOf` chạy mỗi lần vẽ và mỗi lần gõ. */
const holders = new WeakMap<object, Map<string, string>>();

function holdersIn(nodes: Record<string, TreeNode>): Map<string, string> {
  let found = holders.get(nodes);
  if (found) return found;
  found = new Map();
  // Bản gốc đứng trước, vì ví dụ của một request theo nó là của nó.
  const ordered = Object.values(nodes).toSorted((a, b) => Number(!!a.link) - Number(!!b.link));
  for (const { id, examples } of ordered) {
    for (const one of examples) if (!found.has(one.id)) found.set(one.id, id);
  }
  holders.set(nodes, found);
  return found;
}

/** Phần tử mà tab này đang sửa. `null` khi tab không sửa phần tử nào. */
export function itemOf({ type, id }: TabData): string | null {
  if (type === 'item') return id;
  return type === EXAMPLE ? ownerOf(id) : null;
}

export const openOf = (tab: TabData): OpenDoc | undefined => docOf(itemOf(tab) ?? '');

export const openOwner = async (example: string): Promise<void> => {
  const owner = ownerOf(example);
  if (owner) await openDoc(owner);
};

export interface OwnedExample {
  request: string;
  example: ExampleDoc;
  /** Đứng thứ mấy trong request, tính từ 0. */
  index: number;
}

export function exampleOf(id: string): OwnedExample | null {
  const request = ownerOf(id);
  const list = examplesIn(docOf(request ?? ''));
  const index = list.findIndex((one) => one.id === id);
  const example = list[index];
  return request && example ? { request, example, index } : null;
}

/** Ví dụ với chữ đang sửa của nó. `null` khi request chứa nó chưa đọc xong hoặc nó không còn. */
export function useExample(id: string): OwnedExample | null {
  const example = useDocs(() => exampleOf(id)?.example ?? null);
  // Kéo đổi thứ tự thì ví dụ vẫn vậy, chỉ chỗ đứng là khác.
  useDocs(() => exampleOf(id)?.index);
  return example && exampleOf(id);
}

/** Sửa ví dụ là sửa bản nháp của request chứa nó. */
export function editExample(
  id: string,
  change: Partial<ExampleDoc> | ((example: ExampleDoc) => Partial<ExampleDoc>),
): void {
  const request = ownerOf(id);
  if (!request) return;
  editDoc<'request'>(request, ({ examples }) => ({
    examples: examples.map((one) =>
      one.id === id ? { ...one, ...(typeof change === 'function' ? change(one) : change) } : one,
    ),
  }));
}
