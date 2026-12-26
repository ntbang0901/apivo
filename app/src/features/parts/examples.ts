import type { ExampleDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { amendItem, docOf, editDoc } from '@/state/docs';
import { isDraft } from '@/state/drafts';
import { EXAMPLE, editExample, examplesIn } from '@/state/examples';
import { allTabs, removeTab } from '@/state/tabs';
import { attempt } from './items';
import { undoable } from './undo';

type Work = (examples: ExampleDoc[]) => ExampleDoc[];

/**
 * Đổi danh sách ví dụ của một request ngay trong file, chữ chưa lưu ở phần khác vẫn chưa lưu. Request
 * chưa có file thì đổi trong nháp. Trả về danh sách cũ, hoặc `null` khi không đổi được.
 */
export async function changeExamples(request: string, work: Work): Promise<ExampleDoc[] | null> {
  const open = docOf(request);
  if (isDraft(open)) {
    const old = examplesIn(open);
    editDoc<'request'>(request, { examples: work(old) });
    return old;
  }
  let old: ExampleDoc[] | null = null;
  const done = await attempt(t('Chưa sửa được ví dụ'), async () => {
    await amendItem<'request'>(request, (doc) => {
      old ??= doc.examples;
      return { ...doc, examples: work(doc.examples) };
    });
    return true;
  });
  return done ? old : null;
}

/**
 * Request theo một bản gốc hiện ra chính những ví dụ của bản gốc. Sửa chúng ở đây là bắt đầu có ví dụ
 * riêng, nên phải mang ID mới để không lẫn với bản gốc. Trả về ID mới của những ví dụ được hỏi.
 */
async function ownExamples(request: string, ids: string[]): Promise<string[]> {
  if (isDraft(docOf(request))) return ids;
  const fresh = new Map<string, string>();
  const rename = (id: string) => {
    const next = fresh.get(id) ?? crypto.randomUUID();
    fresh.set(id, next);
    return next;
  };
  await attempt(t('Chưa sửa được ví dụ'), async () => {
    const { doc } = await call('item.read', { id: request });
    const isShared =
      doc.kind === 'request' && doc.link && !doc.link.own.includes('examples') && doc.examples[0];
    if (!isShared) return;
    await amendItem<'request'>(request, (doc) => ({
      ...doc,
      examples: doc.examples.map((one) => ({ ...one, id: rename(one.id) })),
    }));
  });
  return ids.map((id) => fresh.get(id) ?? id);
}

const takenName = (name: string, taken: string[]): string => {
  if (!taken.includes(name)) return name;
  let count = 2;
  while (taken.includes(`${name} ${count}`)) count += 1;
  return `${name} ${count}`;
};

/** Tên theo mã trạng thái, thêm số khi đã có ví dụ cùng tên. */
export function suggestExampleName(status: number, reason: string, list: { name: string }[]) {
  const name = [status || '', reason].join(' ').trim() || t('Ví dụ mới');
  return takenName(
    name,
    list.map((one) => one.name),
  );
}

/** `false` khi chưa lưu được. */
export async function addExample(request: string, example: ExampleDoc): Promise<boolean> {
  await ownExamples(request, []);
  return (await changeExamples(request, (list) => [...list, example])) !== null;
}

/** Sửa một ví dụ ngay trong file, dùng cho việc làm ở ngoài khung sửa của nó. Trả về bản cũ. */
export async function amendExample(
  request: string,
  id: string,
  change: (example: ExampleDoc) => Partial<ExampleDoc>,
): Promise<ExampleDoc | null> {
  const [own] = await ownExamples(request, [id]);
  const old = await changeExamples(request, (list) =>
    list.map((one) => (one.id === own ? { ...one, ...change(one) } : one)),
  );
  return old?.find((one) => one.id === own) ?? null;
}

export async function renameExample(request: string, id: string, name: string): Promise<void> {
  await amendExample(request, id, () => ({ name }));
}

/** Mỗi request chỉ có một mốc, nên đặt ví dụ này làm mốc là bỏ mốc cũ. */
export async function setBaseline(request: string, id: string, isOn: boolean): Promise<void> {
  const [own] = await ownExamples(request, [id]);
  const old = await changeExamples(request, (list) =>
    list.map((one) => ({ ...one, baseline: isOn && one.id === own })),
  );
  if (!old) return;
  const name = old.find((one) => one.id === own)?.name ?? '';
  const before = new Set(old.filter(({ baseline }) => baseline).map((one) => one.id));
  undoable(
    isOn ? t('“{name}” giờ là mốc của request', { name }) : t('Đã bỏ mốc “{name}”', { name }),
    () =>
      changeExamples(request, (list) =>
        list.map((one) => ({ ...one, baseline: before.has(one.id) })),
      ),
  );
}

export async function duplicateExamples(request: string, ids: string[]): Promise<string[]> {
  const own = await ownExamples(request, ids);
  const copies = new Map(own.map((id) => [id, crypto.randomUUID() as string]));
  await changeExamples(request, (list) =>
    list.flatMap((one) => {
      const id = copies.get(one.id);
      const name = t('{name} (bản sao)', { name: one.name });
      return id ? [one, { ...one, id, name, baseline: false }] : [one];
    }),
  );
  return [...copies.values()];
}

export async function removeExamples(request: string, ids: string[]): Promise<void> {
  const own = await ownExamples(request, ids);
  const isGone = ({ id }: { id: string }) => own.includes(id);
  const typed = examplesIn(docOf(request)).filter(isGone);
  // Chữ chưa lưu của request vẫn giữ, chỉ tab của ví dụ là không còn gì để hiện.
  for (const tab of allTabs()) if (tab.type === EXAMPLE && isGone(tab)) removeTab(tab, true);
  const old = await changeExamples(request, (list) => list.filter((one) => !isGone(one)));
  if (!old) return;
  const title =
    ids.length === 1
      ? t('Đã xóa ví dụ “{name}”', { name: old.find(isGone)?.name ?? '' })
      : t('Đã xóa {count} ví dụ', { count: ids.length });
  // Chỉ thêm lại những ví dụ vừa xóa, để không mất ví dụ được lưu thêm trong lúc đó.
  undoable(title, async () => {
    await changeExamples(request, (now) => {
      const next = [...now];
      old.forEach((example, index) => {
        if (isGone(example)) next.splice(Math.min(index, next.length), 0, example);
      });
      return next;
    });
    // Lúc xóa còn chữ chưa lưu trong ví dụ thì chữ đó cũng về, và vẫn là chưa lưu.
    for (const example of typed) editExample(example.id, example);
  });
}

/** `index` đếm khi các ví dụ còn đứng ở chỗ cũ, như khi chuyển phần tử của cây. */
export async function moveExamples(request: string, ids: string[], index: number): Promise<void> {
  const own = await ownExamples(request, ids);
  const isMoving = ({ id }: ExampleDoc) => own.includes(id);
  await reorderExamples(request, (list) => {
    const stay = (part: ExampleDoc[]) => part.filter((one) => !isMoving(one));
    return [...stay(list.slice(0, index)), ...list.filter(isMoving), ...stay(list.slice(index))];
  });
}

export async function reorderExamples(request: string, work: Work, title = ''): Promise<void> {
  await ownExamples(request, []);
  const old = await changeExamples(request, work);
  if (!old) return;
  const place = new Map(old.map(({ id }, index) => [id, index]));
  const rank = ({ id }: ExampleDoc) => place.get(id) ?? place.size;
  const back = () => changeExamples(request, (list) => list.toSorted((a, b) => rank(a) - rank(b)));
  undoable(title, back, { quiet: !title });
}
