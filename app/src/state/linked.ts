import type { LinkDoc, LinkPart, RequestDoc, TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { docOf, editDoc, type OpenDoc, openDoc, rewrite, useDocs } from './docs';
import { addOwn, dropOwn, partsBetween, withParts } from './requestParts';
import { nodeOf, useTree } from './tree';

/** Đặt tên khác hay lưu thêm ví dụ cho bản này là chuyện của riêng nó, nên không cần hỏi. */
const NEVER_ASKED: LinkPart[] = ['name', 'examples'];

const linkOf = (open: OpenDoc | undefined): LinkDoc | null =>
  (open?.doc.kind === 'request' && open.doc.link) || null;

/** Các phần đang theo bản gốc mà người dùng vừa sửa, và chưa chọn sửa ở đâu. */
export function undecidedParts(open: OpenDoc | undefined): LinkPart[] {
  const link = linkOf(open);
  if (!link || !open?.saved) return [];
  const settled = [...NEVER_ASKED, ...(open.kept ?? [])];
  const before = open.saved.doc.kind === 'request' ? open.saved.doc.link?.own : [];
  return link.own.filter((part) => !settled.includes(part) && !before?.includes(part));
}

export interface Linked {
  own: LinkPart[];
  undecided: LinkPart[];
  /** Trống khi không còn thấy bản gốc trong workspace. */
  origin: TreeNode | null;
  /** Số request đang theo cùng bản gốc này. */
  copies: number;
}

/** `null` khi request này không theo ai. */
export function useLinked(id: string): Linked | null {
  const open = useDocs(({ docs }) => docs[id]);
  const nodes = useTree((state) => state.nodes);
  const link = linkOf(open);
  if (!link) return null;
  const isLost = nodes[id]?.link?.lost ?? false;
  return {
    own: link.own,
    undecided: undecidedParts(open),
    origin: (!isLost && nodes[link.to]) || null,
    copies: Object.values(nodes).filter((node) => node.link?.to === link.to).length,
  };
}

/** Từ giờ những phần này được viết riêng, kể cả khi chữ còn giống bản gốc. */
export function writeHere(id: string, parts: LinkPart[]): void {
  const open = docOf(id);
  if (open?.doc.kind !== 'request' || !open.doc.link) return;
  const link = addOwn(open.doc.link, parts);
  replaceRequest(open, { ...open.doc, link }, [...(open.kept ?? []), ...parts]);
}

const replaceRequest = (open: OpenDoc, doc: RequestDoc, kept: LinkPart[]): void =>
  rewrite({ ...open, doc: { ...doc, kind: 'request' }, kept });

/** Bỏ phần viết riêng, lấy lại của bản gốc. Trả về hàm làm ngược lại. */
export async function followAgain(id: string, parts: LinkPart[]): Promise<() => void> {
  const link = linkOf(docOf(id));
  const origin = link && (await call('item.read', { id: link.to })).doc;
  const open = docOf(id);
  if (origin?.kind !== 'request' || open?.doc.kind !== 'request' || !open.doc.link) return () => {};
  const { doc: old, kept = [] } = open;
  const doc = { ...withParts(old, origin, parts), link: dropOwn(open.doc.link, parts) };
  const isGone = (part: LinkPart) => parts.includes(part);
  replaceRequest(
    open,
    doc,
    kept.filter((part) => !isGone(part)),
  );
  return () => {
    const now = docOf(id);
    if (now?.doc.kind !== 'request' || !now.doc.link) return;
    const link = addOwn(now.doc.link, parts);
    const back = { ...withParts(now.doc, old, parts), link };
    replaceRequest(now, back, [...(now.kept ?? []), ...kept.filter(isGone)]);
  };
}

/**
 * Đưa những gì vừa sửa sang bản gốc và trả phần đó ở đây về như cũ. Bản gốc chưa được lưu, để người
 * dùng xem lại trước khi mọi bản khác đổi theo. `false` khi bản gốc đang có chữ khác chưa lưu ở đó.
 */
export async function editOrigin(id: string, parts: LinkPart[]): Promise<boolean> {
  const link = linkOf(docOf(id));
  if (!link) return false;
  await openDoc(link.to);
  const open = docOf(id);
  const origin = docOf(link.to);
  if (open?.doc.kind !== 'request' || open.saved?.doc.kind !== 'request' || !open.doc.link) {
    return false;
  }
  if (origin?.doc.kind !== 'request' || origin.saved?.doc.kind !== 'request') return false;
  const { doc } = open;
  const taken = partsBetween(origin.saved.doc, origin.doc);
  if (parts.some((part) => taken.includes(part))) return false;
  editDoc<'request'>(link.to, (now) => withParts(now, doc, parts));
  const back = withParts(doc, open.saved.doc, parts);
  replaceRequest(open, { ...back, link: dropOwn(open.doc.link, parts) }, open.kept ?? []);
  return true;
}

/** Request này theo `target`, trực tiếp hoặc qua các bản trung gian. */
export function follows(id: string, target: string): boolean {
  const seen = new Set<string>();
  for (let at: string | undefined = id; at && !seen.has(at); at = nodeOf(at)?.link?.to) {
    if (at === target) return true;
    seen.add(at);
  }
  return false;
}
