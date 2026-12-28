import type { RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc, moveDraft } from '@/state/docs';
import { equal } from '@/state/equal';
import { toast } from '@/ui/toast';

const ADDRESS = ['method', 'url', 'params', 'pathParams'] as const;
/** Tên, script và tài liệu là của riêng request đang mở nên không bao giờ bị thay. */
const EVERYTHING = [...ADDRESS, 'headers', 'auth', 'body', 'settings'] as const;

type Key = keyof RequestDoc;

/** Request chưa ai soạn gì. Tên và method không tính, vì chúng chưa phải là nội dung để mất. */
export function isBlank(doc: RequestDoc, ignored: readonly Key[] = []): boolean {
  const blank = blankRequest({ name: doc.name, method: doc.method });
  return (Object.keys(blank) as Key[]).every(
    (key) => ignored.includes(key) || equal(doc[key], blank[key]),
  );
}

/** Như `isBlank`, nhưng người dùng đã gõ một phần địa chỉ. */
export const hasOnlyAddress = (doc: RequestDoc): boolean => isBlank(doc, ADDRESS);

interface Fill {
  before: Partial<RequestDoc>;
  after: Partial<RequestDoc>;
  parent: string | null;
}

const fills = new Map<string, Fill>();

function take(doc: RequestDoc, keys: readonly Key[]): Partial<RequestDoc> {
  return Object.fromEntries(keys.map((key) => [key, doc[key]]));
}

/** Chỉ thay method, địa chỉ và params. Trả về cách hoàn tác. */
export const fillAddress = (id: string, doc: RequestDoc) => fill(id, doc, ADDRESS);

/** Thay mọi thứ quyết định request được gửi ra sao. Trả về cách hoàn tác. */
export const fillEverything = (id: string, doc: RequestDoc) => fill(id, doc, EVERYTHING);

function fill(id: string, doc: RequestDoc, keys: readonly Key[]): () => void {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return () => {};
  const step = { before: take(open.doc, keys), after: take(doc, keys), parent: open.parent };
  fills.set(id, step);
  editDoc<'request'>(id, step.after);
  return () => undo(id, step);
}

function undo(id: string, { before, parent }: Fill): void {
  fills.delete(id);
  if (!docOf(id)) {
    toast(t("This request was closed or just saved, so this can't be undone"), { kind: 'warn' });
    return;
  }
  editDoc<'request'>(id, before);
  moveDraft(id, parent);
}

/** Hoàn tác lần điền gần nhất, trừ khi người dùng đã sửa tiếp. Trả về `false` khi không làm gì. */
export function undoFill(id: string): boolean {
  const step = fills.get(id);
  const doc = docOf(id)?.doc;
  if (!step || doc?.kind !== 'request') return false;
  if (!equal(take(doc, Object.keys(step.after) as Key[]), step.after)) return false;
  undo(id, step);
  return true;
}
