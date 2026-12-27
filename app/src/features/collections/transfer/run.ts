import type { Transfer } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt, describeItems } from '@/features/parts/items';
import { leftBehind } from '@/features/parts/leftBehind';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';

export interface Move extends Transfer {
  isMove: boolean;
  /** Tên để báo khi chỉ có một phần tử, cho lúc nó không nằm trong cây đang mở. */
  name?: string;
}

/** Chuyển hoặc chép sang workspace khác. Trả về ID ở nơi nhận, hoặc `null` khi không được. */
export async function transfer(
  { isMove, name: known, ...params }: Move,
  target: string,
): Promise<string[] | null> {
  const { from, to } = params;
  const { name: shown, count } = describeItems(params.ids);
  const name = known ?? shown;
  const done = await attempt(isMove ? t('Chưa chuyển được') : t('Chưa chép được'), () =>
    call(isMove ? 'item.moveTo' : 'item.copyTo', params),
  );
  if (!done) return null;
  const { created, trash, detached, secrets, files, kept } = done;
  const values = { name, count, target };
  const title = name && count === 1 ? titleOfOne(isMove, values) : titleOfMany(isMove, values);
  undoable(
    title,
    () =>
      attempt(t('Chưa hoàn tác được'), () =>
        call('item.undoTransfer', {
          ...(from && { from }),
          ...(to && { to }),
          created,
          trash,
          files,
        }),
      ),
    { description: leftBehind(secrets, detached, kept) },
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
