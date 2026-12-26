import type { ExampleDoc } from '@/engine/api';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { amendItem } from '@/state/docs';
import { nodeOf } from '@/state/tree';
import { byName } from './view';

/** Đổi danh sách mẫu của một request. Trả về danh sách cũ, hoặc `null` khi không đổi được. */
async function change(
  request: string,
  work: (examples: ExampleDoc[]) => ExampleDoc[],
): Promise<ExampleDoc[] | null> {
  let old: ExampleDoc[] | null = null;
  const done = await attempt(t('Chưa sửa được mẫu'), async () => {
    await amendItem<'request'>(request, (doc) => {
      old ??= doc.examples;
      return { ...doc, examples: work(doc.examples) };
    });
    return true;
  });
  return done ? old : null;
}

export async function renameExample(request: string, id: string, name: string): Promise<void> {
  await change(request, (list) => list.map((one) => (one.id === id ? { ...one, name } : one)));
}

export async function duplicateExamples(request: string, ids: string[]): Promise<void> {
  const copies = new Map(ids.map((id) => [id, crypto.randomUUID()]));
  await change(request, (list) =>
    list.flatMap((one) => {
      const id = copies.get(one.id);
      return id ? [one, { ...one, id }] : [one];
    }),
  );
}

export async function removeExamples(request: string, ids: string[]): Promise<void> {
  const name = nodeOf(request)?.examples.find(({ id }) => id === ids[0])?.name ?? '';
  const old = await change(request, (list) => list.filter(({ id }) => !ids.includes(id)));
  if (!old) return;
  const title =
    ids.length === 1
      ? t('Đã xóa mẫu “{name}”', { name })
      : t('Đã xóa {count} mẫu', { count: ids.length });
  // Chỉ thêm lại những mẫu vừa xóa, để không mất mẫu được lưu thêm trong lúc đó.
  undoable(title, () =>
    change(request, (now) => {
      const next = [...now];
      old.forEach((example, index) => {
        if (ids.includes(example.id)) next.splice(Math.min(index, next.length), 0, example);
      });
      return next;
    }),
  );
}

/** `index` đếm khi các mẫu còn đứng ở chỗ cũ, như khi chuyển phần tử của cây. */
export async function moveExamples(request: string, ids: string[], index: number): Promise<void> {
  const isMoving = ({ id }: ExampleDoc) => ids.includes(id);
  await reorder(request, (list) => {
    const stay = (part: ExampleDoc[]) => part.filter((one) => !isMoving(one));
    return [...stay(list.slice(0, index)), ...list.filter(isMoving), ...stay(list.slice(index))];
  });
}

export async function sortExamples(request: string): Promise<void> {
  const name = nodeOf(request)?.name ?? '';
  const title = t('Đã sắp các mẫu của “{name}” theo tên', { name });
  await reorder(request, (list) => list.toSorted((a, b) => byName(a.name, b.name)), title);
}

async function reorder(
  request: string,
  work: (list: ExampleDoc[]) => ExampleDoc[],
  title = '',
): Promise<void> {
  const old = await change(request, work);
  if (!old) return;
  const place = new Map(old.map(({ id }, index) => [id, index]));
  const rank = ({ id }: ExampleDoc) => place.get(id) ?? place.size;
  const back = () => change(request, (list) => list.toSorted((a, b) => rank(a) - rank(b)));
  undoable(title, back, { quiet: !title });
}
