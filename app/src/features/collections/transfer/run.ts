import type { LeftVariables, Transfer } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt, describeItems } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { hasUnsaved } from '@/state/drafts';
import { everythingIn } from '@/state/tree';
import { confirm } from '@/ui/dialogs';

export interface Move extends Transfer {
  isMove: boolean;
}

/** Workspace kia chỉ nhận những gì có trong file, nên chữ chưa lưu phải được lưu trước. */
export async function savedForTransfer(ids: string[]): Promise<boolean> {
  const inside = ids.flatMap((id) => everythingIn(id).map((node) => node.id));
  const unsaved = inside.filter((id) => hasUnsaved(docOf(id)));
  if (!unsaved.length) return true;
  const { name, count } = describeItems(unsaved);
  const isAgreed = await confirm({
    title:
      count === 1
        ? t('“{name}” còn thay đổi chưa lưu', { name })
        : t('{count} mục còn thay đổi chưa lưu', { count }),
    message: t('Workspace kia chỉ nhận nội dung đã lưu.'),
    confirmLabel: t('Lưu rồi tiếp tục'),
  });
  if (!isAgreed) return false;
  for (const id of unsaved) if (!(await save(id))) return false;
  return true;
}

/** Chuyển hoặc chép sang workspace khác. Trả về ID ở nơi nhận, hoặc `null` khi không được. */
export async function transfer(
  { isMove, ...params }: Move,
  target: string,
): Promise<string[] | null> {
  const { from, to } = params;
  const { name, count } = describeItems(params.ids);
  const done = await attempt(isMove ? t('Chưa chuyển được') : t('Chưa chép được'), () =>
    call(isMove ? 'item.moveTo' : 'item.copyTo', params),
  );
  if (!done) return null;
  const { created, trash, detached, secrets } = done;
  const values = { name, count, target };
  const title = name && count === 1 ? titleOfOne(isMove, values) : titleOfMany(isMove, values);
  undoable(
    title,
    () =>
      attempt(t('Chưa hoàn tác được'), () =>
        call('item.undoTransfer', { ...(from && { from }), ...(to && { to }), created, trash }),
      ),
    { description: notes(secrets, detached) },
  );
  return done.ids;
}

type Values = { name: string; count: number; target: string };

const titleOfOne = (isMove: boolean, values: Values) =>
  isMove
    ? t('Đã chuyển “{name}” sang “{target}”', values)
    : t('Đã chép “{name}” sang “{target}”', values);

const titleOfMany = (isMove: boolean, values: Values) =>
  isMove
    ? t('Đã chuyển {count} mục sang “{target}”', values)
    : t('Đã chép {count} mục sang “{target}”', values);

export const variableNames = (left: LeftVariables[]): string =>
  left.map(({ name, variables }) => `${variables.join(', ')} (${name})`).join('; ');

function notes(secrets: LeftVariables[], detached: number): string | undefined {
  const lines = [
    secrets.length > 0 &&
      t('Giá trị bí mật không đi theo, hãy nhập lại ở đó: {names}.', {
        names: variableNames(secrets),
      }),
    detached > 0 &&
      t('{count} request ở lại từng theo bản vừa chuyển nay đã tách riêng, nội dung còn nguyên.', {
        count: detached,
      }),
  ].filter(Boolean);
  return lines.length ? lines.join(' ') : undefined;
}
