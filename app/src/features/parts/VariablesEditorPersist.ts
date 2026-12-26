import type { LocalValue, VariableDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { amendItem, docOf, editDoc } from '@/state/docs';
import { valueText } from '@/state/localValues';
import { confirm } from '@/ui/dialogs';
import { attempt } from './items';
import { undoable } from './undo';

/** Dòng đang có hiệu lực của một tên, như phần ruột chọn: dòng cuối cùng không bị tắt. */
function placeOf(rows: VariableDoc[], name: string): number {
  const enabled = rows.findLastIndex((row) => row.name === name && row.enabled);
  return enabled >= 0 ? enabled : rows.findLastIndex((row) => row.name === name);
}

export interface Changeable {
  /** Giá trị Current khác Initial, ghi vào file được. */
  persist: LocalValue[];
  /** Mọi giá trị Current bỏ được. */
  reset: LocalValue[];
  /** Số biến bí mật đang có giá trị, không đụng tới. */
  secrets: number;
}

/** Giá trị Current nào của bảng này ghi được vào file hay bỏ được. */
export function changeable(rows: VariableDoc[], local: LocalValue[]): Changeable {
  const found: Changeable = { persist: [], reset: [], secrets: 0 };
  for (const one of local) {
    const row = rows[placeOf(rows, one.name)];
    if (!row || !one.name) continue;
    if (one.secret || row.secret) {
      found.secrets += 1;
      continue;
    }
    found.reset.push(one);
    if (!one.removed && valueText(one.value) !== valueText(row.value)) found.persist.push(one);
  }
  return found;
}

/** Sửa biến ngay trong file; môi trường hay collection chưa lưu thì sửa bản đang soạn. */
async function changeVariables(
  scope: string,
  change: (rows: VariableDoc[]) => VariableDoc[],
): Promise<void> {
  const open = docOf(scope);
  if (open && !open.saved && 'variables' in open.doc) {
    editDoc<'environment'>(scope, { variables: change(open.doc.variables) });
    return;
  }
  await amendItem<'environment'>(scope, (doc) => ({ ...doc, variables: change(doc.variables) }));
}

const set = (scope: string, { name, value, removed }: LocalValue) =>
  call('variables.set', { scope, name, value, secret: false, removed });

const forget = async (scope: string, values: LocalValue[]) => {
  for (const { name } of values) await call('variables.forget', { scope, name });
};

/** Ghi giá trị Current vào Initial rồi mới bỏ Current, để không lúc nào giá trị chỉ còn trên màn hình. */
export async function persist(
  scope: string,
  rows: VariableDoc[],
  values: LocalValue[],
  secrets = 0,
): Promise<void> {
  const [first] = values;
  if (!first) return;
  if (values.length > 1) {
    const ok = await confirm({
      title: t('Ghi {count} giá trị Current vào Initial?', { count: values.length }),
      message: t('Initial nằm trong file của workspace, ai có file cũng đọc được.'),
      confirmLabel: t('Ghi vào file'),
    });
    if (!ok) return;
  }
  await attempt(t('Chưa ghi được vào file'), async () => {
    let before: VariableDoc[] | undefined;
    await changeVariables(scope, (variables) => {
      before ??= variables;
      const next = [...variables];
      for (const { name, value } of values) {
        const at = placeOf(next, name);
        const row = next[at] ?? rows[placeOf(rows, name)];
        if (row) next[at < 0 ? next.length : at] = { ...row, value };
      }
      return next;
    });
    await forget(scope, values);
    const back = () =>
      attempt(t('Chưa hoàn tác được'), async () => {
        await changeVariables(scope, (variables) => restored(variables, before ?? [], values));
        for (const value of values) await set(scope, value);
      });
    const title =
      values.length > 1
        ? t('Đã ghi {count} giá trị vào Initial', { count: values.length })
        : t('Đã ghi giá trị của “{name}” vào Initial', { name: first.name });
    const description = secrets
      ? t('Bỏ qua {count} biến bí mật, vì ghi vào file là lộ chúng.', { count: secrets })
      : undefined;
    undoable(title, back, { description });
  });
}

/** Trả Initial của những biến vừa ghi về như cũ; dòng mà lúc đó file chưa có thì bỏ đi. */
function restored(now: VariableDoc[], before: VariableDoc[], values: LocalValue[]): VariableDoc[] {
  const next = [...now];
  for (const { name } of values) {
    const at = placeOf(next, name);
    const row = next[at];
    if (!row) continue;
    const old = before[placeOf(before, name)];
    if (old) next[at] = { ...row, value: old.value };
    else next.splice(at, 1);
  }
  return next;
}

/** Bỏ giá trị Current để dùng lại Initial. */
export async function reset(scope: string, values: LocalValue[], secrets = 0): Promise<void> {
  const [first] = values;
  if (!first) return;
  if (values.length > 1) {
    const ok = await confirm({
      title: t('Bỏ {count} giá trị Current?', { count: values.length }),
      message: t('Máy này sẽ dùng lại Initial.'),
      confirmLabel: t('Bỏ'),
      danger: true,
    });
    if (!ok) return;
  }
  await attempt(t('Chưa bỏ được giá trị riêng'), async () => {
    await forget(scope, values);
    const back = () =>
      attempt(t('Chưa hoàn tác được'), async () => {
        for (const value of values) await set(scope, value);
      });
    const title =
      values.length > 1
        ? t('Đã bỏ {count} giá trị Current', { count: values.length })
        : t('Đã bỏ giá trị Current của “{name}”', { name: first.name });
    const description = secrets
      ? t('Giữ nguyên {count} biến bí mật.', { count: secrets })
      : undefined;
    undoable(title, back, { description });
  });
}
