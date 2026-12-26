import type { Restored, TrashItem } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { type Destination, placeOf } from '@/features/parts/DestinationFields';
import { attempt, standsAlone } from '@/features/parts/items';
import { workspaceName } from '@/features/parts/otherWorkspaces';
import { t } from '@/i18n';
import { goTo } from '@/state/links';
import { useSession } from '@/state/session';
import { confirm, openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { toast, toastError } from '@/ui/toast';
import { RestoreDialog } from './RestoreDialog';

/** Đưa về chỗ cũ. Chỗ cũ không còn thì hỏi chỗ khác, vì thứ đã xóa không được kẹt lại ở đây. */
export async function restore(items: TrashItem[]): Promise<void> {
  const done: Restored[] = [];
  const homeless: TrashItem[] = [];
  let reason = '';
  try {
    for (const item of items) {
      try {
        done.push(await call('trash.restore', { id: item.id }));
      } catch (error) {
        if (!(error instanceof EngineError) || error.code !== 'refused') throw error;
        homeless.push(item);
        reason = errorMessage(error);
      }
    }
  } catch (error) {
    toastError(t('Chưa khôi phục được'), error);
  }
  announce(items, done);
  for (const isRoot of [true, false]) {
    const group = homeless.filter(({ kind }) => standsAlone(kind) === isRoot);
    if (group.length) await restoreElsewhere(group, reason);
  }
}

export async function restoreElsewhere(items: TrashItem[], reason?: string): Promise<void> {
  await openDialog((close) => <RestoreDialog items={items} reason={reason} close={close} />);
}

export async function restoreTo(items: TrashItem[], destination: Destination): Promise<boolean> {
  const { path } = destination;
  if (!path) return false;
  let place = placeOf(destination);
  const done: Restored[] = [];
  const isDone = await attempt(t('Chưa khôi phục được'), async () => {
    for (const { id } of items) {
      const restored = await call('trash.restore', { id, workspace: path, place: {}, ...place });
      done.push(restored);
      // Collection mới chỉ được tạo một lần, những thứ sau vào chung với thứ đầu tiên.
      if (restored.parent) place = { place: { parent: restored.parent } };
    }
    return true;
  });
  announce(items, done);
  // Đã về được một phần thì phần còn lại vẫn nằm trong thùng rác, hộp chọn này không còn đúng nữa.
  return isDone !== null || done.length > 0;
}

function announce(items: TrashItem[], done: Restored[]): void {
  const [first] = done;
  if (!first) return;
  const target = workspaceName(first.workspace);
  const isAway = first.workspace !== useSession.getState().workspace?.id;
  const name = items.length === 1 ? items[0]?.name : undefined;
  const left = done.flatMap((one) => one.left);
  toast(titleOf({ name, count: done.length, target: isAway ? target : '' }), {
    kind: 'ok',
    description: left.length
      ? t('Giá trị bí mật không đi theo, hãy nhập lại: {names}.', { names: left.join(', ') })
      : undefined,
    action: {
      label: t('Mở'),
      run: () => void goTo({ workspace: first.workspace, item: first.id, example: null }),
    },
  });
}

function titleOf({ name, count, target }: { name?: string; count: number; target: string }) {
  if (name === undefined) {
    return target
      ? t('Đã khôi phục {count} mục về “{target}”', { count, target })
      : t('Đã khôi phục {count} mục', { count });
  }
  return target
    ? t('Đã khôi phục “{name}” về “{target}”', { name, target })
    : t('Đã khôi phục “{name}”', { name });
}

/** Việc duy nhất ở đây không lấy lại được, nên luôn hỏi trước. */
export async function purge(items: TrashItem[]): Promise<void> {
  const [first] = items;
  if (!first) return;
  const count = items.length;
  const inside = items.reduce((sum, item) => sum + item.inside, 0);
  const isAgreed = await confirm({
    title:
      count === 1
        ? t('Xóa hẳn “{name}”?', { name: namedOr(first.name) })
        : t('Xóa hẳn {count} mục?', { count }),
    message: inside
      ? t('Mất cả {count} phần tử nằm bên trong, và không lấy lại được.', { count: inside })
      : t('Việc này không lấy lại được.'),
    confirmLabel: t('Xóa hẳn'),
    danger: true,
  });
  if (!isAgreed) return;
  await attempt(t('Chưa xóa được'), async () => {
    await call('trash.purge', { ids: items.map(({ id }) => id) });
    toast(t('Đã xóa hẳn {count} mục', { count }), { kind: 'ok' });
  });
}
