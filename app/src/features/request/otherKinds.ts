import type { Doc, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { blankRequest } from '@/state/blank';
import { docOf, type OpenDoc, rewrite } from '@/state/docs';
import { newDraft } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import type { CommonDoc } from '../parts/common';
import { undoable } from '../parts/undo';

type From = (request: RequestDoc) => Doc;

/** Đổi một request sang loại khác, đứng cuối menu chọn method. */
export function otherKinds(id: string): MenuEntry[] {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return [];
  const request = open.doc;
  const entries = contributions('itemKinds').flatMap(({ from, title }) => {
    if (!from) return [];
    const name = title();
    // Request đã có file thì không đổi tại chỗ, vì những gì loại kia không có sẽ mất theo.
    return open.saved
      ? {
          label: t('Tạo {name} từ request này', { name }),
          onSelect: () => beside(open, from(request)),
        }
      : { label: name, onSelect: () => change(id, from, name) };
  });
  return entries.length ? ['-', { heading: t('Loại khác') }, ...entries] : [];
}

function beside({ id }: OpenDoc, doc: Doc): void {
  newDraft(doc, nodeOf(id)?.parent ?? null, { after: { type: 'item', id } });
}

function change(id: string, from: From, name: string): void {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return;
  const before = open.doc;
  // Request trống đổi sang loại khác vẫn là nháp trống, đóng lại thì không phải hỏi.
  rewrite({ ...open, doc: from(before), blank: from(blankRequest()) });
  undoable(t('Đã đổi sang {name}', { name }), () => {
    const now = docOf(id);
    if (!now) return;
    // Địa chỉ, header… gõ thêm sau khi đổi vẫn được giữ.
    const current = now.doc as Partial<CommonDoc> & { metadata?: CommonDoc['headers'] };
    const { url, params, pathParams, auth, description, tags, metadata } = current;
    const headers = current.headers ?? metadata;
    const typed = Object.fromEntries(
      Object.entries({
        name: now.doc.name,
        url,
        params,
        pathParams,
        headers,
        auth,
        description,
        tags,
        // Loại kia không có phần nào thì giữ phần đó của request cũ.
      }).filter(([, value]) => value !== undefined),
    );
    const { blank: _, ...rest } = now;
    rewrite({
      ...rest,
      ...(open.blank && { blank: open.blank }),
      doc: { ...before, ...typed } as Doc,
    });
  });
}
