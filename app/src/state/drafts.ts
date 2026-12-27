import { useMemo } from 'react';
import type { Doc, Kind, RequestDoc, TreeNode } from '@/engine/api';
import { blankRequest, isUnnamed, newNameOf } from './blank';
import { docOf, type OpenDoc, useDocs } from './docs';
import { equal } from './equal';

/** Mục chưa có chỗ trong cây. Nó tự được giữ lại, nên đóng tab không làm mất gì. */
export const isDraft = (open: OpenDoc | undefined): open is OpenDoc => open?.saved === null;

const emptyRequest = (): Doc => ({ kind: 'request', ...blankRequest() });

/** Chưa ai gõ gì vào, nên đóng tab là bỏ luôn. */
export const isUntouched = ({ doc, copied = false, blank }: OpenDoc): boolean =>
  copied || (isUnnamed(doc.name) && equal(doc, { ...(blank ?? emptyRequest()), name: doc.name }));

/** Phần tử có chỗ trong cây mà còn chữ chưa ghi vào file. Đóng lại mà không lưu là mất. */
export const hasUnsaved = (open: OpenDoc | undefined): boolean =>
  open?.dirty === true && open.saved !== null;

/** Có chữ mà người dùng còn phải quay lại: nháp, hoặc phần tử sửa dở. */
export const isUnfinished = (open: OpenDoc): boolean =>
  isDraft(open) ? !isUntouched(open) : hasUnsaved(open);

/** Tên hiện cho người dùng ở mọi nơi: trên tab, đầu trang và trong hộp thoại. */
export const shownName = ({ doc, saved }: OpenDoc): string =>
  'url' in doc && !saved ? suggestName(doc) : doc.name;

/** Mục chưa đặt tên thì lấy phần đường dẫn của URL làm tên. */
export function suggestName({ name, url }: Pick<RequestDoc, 'name' | 'url'>): string {
  const unnamed = newNameOf(name);
  if (!unnamed) return name;
  const address = url.trim().replace(/^[a-z][\w+.-]*:\/\//i, '');
  const slash = address.indexOf('/');
  const path = slash < 0 ? '' : address.slice(slash).replace(/\/+$/, '');
  return path || address || unnamed();
}

/** Số, mã hay biến thì một mình không nói được gì, phải kèm đoạn đứng trước. */
const VAGUE = /^(\d+|:\w+|\{\{[^{}]*\}\}|[0-9a-f-]{8,}|(?=[\w-]*\d)(?=[\w-]*[a-z])[\w-]{10,})$/i;

/**
 * Phần cuối của địa chỉ, cho tab của request chưa đặt tên: nhiều tab cùng API chỉ khác nhau ở đó. Trống
 * khi chưa có địa chỉ.
 */
export function tailName(url: string): string {
  const address = url
    .trim()
    .replace(/^[a-z][\w+.-]*:\/\//i, '')
    .replace(/[?#].*$/, '')
    .replace(/\/+$/, '');
  const [host = '', ...path] = address.split('/');
  const last = path.at(-1);
  if (last === undefined) return host;
  return VAGUE.test(last) && path.length > 1 ? path.slice(-2).join('/') : last;
}

type Shown = Pick<TreeNode, 'id' | 'name' | 'method' | 'url' | 'tags' | 'examples'> & {
  kind: Kind;
};

function describe(docs: Record<string, OpenDoc>): string {
  const drafts = Object.values(docs)
    .filter((open) => isDraft(open) && !isUntouched(open))
    .toSorted((a, b) => (b.at ?? 0) - (a.at ?? 0));
  const shown = drafts.map((open): Shown => {
    const { kind } = open.doc;
    const { method = null, url = '', tags = [], examples = [] } = open.doc as Partial<RequestDoc>;
    return {
      id: open.id,
      kind,
      name: shownName(open),
      method,
      url,
      tags,
      examples: examples.map(({ id, name, response, baseline }) => ({
        id,
        name,
        status: response.status,
        baseline,
      })),
    };
  });
  return JSON.stringify(shown);
}

/** Mọi nháp có chữ, mới nhất đứng đầu, ở dạng cây vẽ được. */
export function useDrafts(): TreeNode[] {
  // Gõ một chữ là mọi phần tử đang mở đổi theo, còn cây chỉ cần vẽ lại khi những gì nó hiện đổi.
  const shown = useDocs(({ docs }) => describe(docs));
  return useMemo(() => {
    const rest = { parent: null, children: [], revision: '' };
    const none = { status: null, color: null, problem: null };
    return (JSON.parse(shown) as Shown[]).map((draft) => ({ ...draft, ...rest, ...none }));
  }, [shown]);
}

/** Đổi khi có thêm hoặc bớt một phần tử còn chữ chưa lưu. */
export function useUnsaved(): Set<string> {
  const ids = useDocs(({ docs }) =>
    Object.values(docs)
      .filter(hasUnsaved)
      .map(({ id }) => id)
      .join(' '),
  );
  return useMemo(() => new Set(ids.split(' ').filter(Boolean)), [ids]);
}

export const draftOf = (id: string): OpenDoc | undefined => {
  const open = docOf(id);
  return isDraft(open) ? open : undefined;
};
