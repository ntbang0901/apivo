import type { Doc, Kind, LeftVariables, Spot } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { editedDocs, renameItem } from '@/state/docs';
import { nameOf, nodeOf, outermost, pathTo, whenTree } from '@/state/tree';
import { toastError } from '@/ui/toast';
import { askBeforeLeaving } from './LeaveDialog';
import { variableNames } from './leftBehind';
import { undoable } from './undo';

export { outermost };

/** Làm một việc và báo ở góc màn hình nếu không được. */
export async function attempt<T>(problem: string, work: () => Promise<T>): Promise<T | null> {
  try {
    return await work();
  } catch (error) {
    toastError(problem, error);
    return null;
  }
}

export async function createItem(doc: Doc, place: Spot): Promise<string | null> {
  const created = await attempt(t('Chưa tạo được'), () => call('item.create', { doc, place }));
  if (!created) return null;
  await whenTree(() => Boolean(nodeOf(created.id)));
  return created.id;
}

export async function rename(id: string, name: string): Promise<void> {
  await attempt(t('Chưa đổi được tên'), () => renameItem(id, name));
}

export async function duplicateItems(ids: string[]): Promise<string[]> {
  const copies: string[] = [];
  const secrets: LeftVariables[] = [];
  await attempt(t('Chưa nhân bản được'), async () => {
    for (const id of outermost(ids)) {
      const copy = await call('item.duplicate', { id, drafts: editedDocs() });
      copies.push(copy.id);
      secrets.push(...copy.secrets);
    }
  });
  if (!copies.length) return copies;
  await whenTree(() => copies.every(nodeOf));
  const names = variableNames(secrets);
  undoable(
    t('Đã nhân bản {count} mục', { count: copies.length }),
    () => attempt(t('Chưa hoàn tác được'), () => call('item.remove', { ids: copies })),
    names
      ? { description: t('Bản sao chưa có giá trị bí mật, hãy nhập lại: {names}.', { names }) }
      : { quiet: true },
  );
  return copies;
}

/** Loại đứng ở cấp ngoài cùng của workspace, không nằm trong phần tử nào. */
export const standsAlone = (kind: Kind | undefined): boolean =>
  kind === 'collection' || kind === 'environment' || kind === 'dataset' || kind === 'mock';

export const nodeName = (id: string | null | undefined): string => {
  const node = nodeOf(id);
  return node ? nameOf(node) : '';
};

/** Tên của một phần tử, hoặc số lượng khi có nhiều. */
export const describeItems = (ids: string[]): { name: string; count: number } => ({
  name: nodeName(ids[0]),
  count: ids.length,
});

/** Lời báo khi bản gốc đi mất và các bản theo nó thành request riêng. */
const detachedNote = (count: number): string | undefined =>
  count
    ? t('{count} request đang theo bản gốc bị xóa đã tách riêng, nội dung còn nguyên.', { count })
    : undefined;

/** Xóa là chuyển vào thùng rác, nên không hỏi lại mà cho hoàn tác. */
export async function removeItems(ids: string[]): Promise<boolean> {
  const items = outermost(ids);
  if (!items.length) return false;
  const { name, count } = describeItems(items);
  const removed = await attempt(t('Chưa xóa được'), () => call('item.remove', { ids: items }));
  if (!removed) return false;
  undoable(
    count === 1
      ? t('Đã chuyển “{name}” vào thùng rác', { name })
      : t('Đã chuyển {count} mục vào thùng rác', { count }),
    () => restore(removed.trash),
    { description: detachedNote(removed.detached) },
  );
  return true;
}

async function restore(trash: string[]): Promise<void> {
  await attempt(t('Chưa khôi phục được'), async () => {
    // Chỗ của mỗi phần tử được ghi lúc những phần tử xóa trước nó đã đi, nên phải lấy lại ngược.
    for (const id of trash.toReversed()) await call('trash.restore', { id });
  });
}

export async function moveItems(ids: string[], place: Spot, title?: string): Promise<boolean> {
  const items = outermost(ids);
  if (!items.length) return false;
  // Chỉ đổi thứ tự thì kết quả nằm ngay dưới con trỏ, không cần báo thêm.
  const quiet = !title && items.every((id) => nodeOf(id)?.parent === (place.parent ?? null));
  const { name, count } = describeItems(items);
  const target = nodeName(place.parent);
  const isHere = whileHere();
  const variables = await variablesLeft(items, place.parent);
  if (!variables) return false;
  let bring: boolean | undefined = false;
  if (variables.left.length) {
    bring = await askBeforeLeaving({
      title:
        count === 1
          ? t('Chuyển “{name}” vào “{target}”', { name, target })
          : t('Chuyển {count} mục vào “{target}”', { count, target }),
      left: variables.left,
      target: variables.collection,
    });
    if (bring === undefined) return false;
  }
  // Workspace khác có thể có phần tử cùng ID.
  if (!isHere()) return false;
  const moved = await attempt(t('Chưa chuyển được'), () =>
    call('item.move', { ids: items, place, ...(bring ? { bring } : {}) }),
  );
  if (!moved) return false;
  await whenTree(() => items.every((id) => nodeOf(id)?.parent === (place.parent ?? null)));
  const { undo, brought } = moved;
  const back = async () => {
    await attempt(t('Chưa hoàn tác được'), () =>
      call('item.putBack', { places: undo, ...(brought ? { brought } : {}) }),
    );
  };
  const words =
    count === 1
      ? t('Đã chuyển “{name}” vào “{target}”', { name, target })
      : t('Đã chuyển {count} mục vào “{target}”', { count, target });
  const description =
    variables.left.length && !bring
      ? t('Biến không đi theo: {names}.', { names: variableNames(variables.left) })
      : undefined;
  undoable(title ?? words, back, { quiet, description });
  return true;
}

/** Biến sẽ mất khi phần tử sang collection khác. `null` khi không hỏi được phần ruột. */
async function variablesLeft(
  ids: string[],
  parent: string | undefined,
): Promise<{ collection: string; left: LeftVariables[] } | null> {
  const home = (id: string) => pathTo(id)[0];
  const collection = parent ? home(parent) : undefined;
  if (!parent || !collection || ids.every((id) => home(id)?.id === collection.id)) {
    return { collection: '', left: [] };
  }
  const needs = await attempt(t('Chưa chuyển được'), () =>
    call('item.needs', { ids, into: parent }),
  );
  return needs && { collection: nameOf(collection), left: needs.variables };
}

export async function revealFile(id: string): Promise<void> {
  await attempt(t('Chưa mở được thư mục'), async () => {
    const { path } = await call('item.read', { id });
    await platform.reveal(path);
  });
}
