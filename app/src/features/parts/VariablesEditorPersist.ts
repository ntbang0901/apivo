import type { LocalValue, VariableDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { amendItem, docOf, editDoc } from '@/state/docs';
import { writeNow } from '@/state/later';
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

const setAll = (scope: string, values: LocalValue[]) =>
  call('variables.setAll', {
    scope,
    values: values.map(({ name, value, removed }) => ({ name, value, removed })),
  });

const forgetAll = (scope: string, values: LocalValue[]) =>
  call('variables.forgetAll', { scope, names: values.map(({ name }) => name) });

/**
 * Giá trị đang có của những biến vừa chọn. Người dùng hay gõ vào Current rồi bấm ngay nút, và script
 * có thể đổi giá trị trong lúc hộp hỏi đang mở, nên bản trên màn hình đã cũ.
 */
async function latest(scope: string, values: LocalValue[]): Promise<LocalValue[]> {
  await writeNow();
  const names = new Set(values.map(({ name }) => name));
  const now = await call('variables.local', { scope });
  return now.filter(({ name, secret }) => names.has(name) && !secret);
}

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
      title: t('Write {count} Current {count:value|values} into Initial?', {
        count: values.length,
      }),
      message: t('Initial is stored in the workspace file, so anyone with the file can read it.'),
      confirmLabel: t('Write to file'),
    });
    if (!ok) return;
  }
  await attempt(t('Could not write to the file'), async () => {
    const kept = (await latest(scope, values)).filter(({ removed }) => !removed);
    if (!kept.length) return;
    // Bản trong file, rồi tới bản đang soạn nếu có: Initial ở hai nơi có thể khác nhau.
    const before: VariableDoc[][] = [];
    await changeVariables(scope, (variables) => {
      before.push(variables);
      const next = [...variables];
      for (const { name, value } of kept) {
        const at = placeOf(next, name);
        const row = next[at] ?? rows[placeOf(rows, name)];
        if (row) next[at < 0 ? next.length : at] = { ...row, value };
      }
      return next;
    });
    await forgetAll(scope, kept);
    const back = () =>
      attempt(t("Couldn't undo"), async () => {
        const copies = [...before];
        await changeVariables(scope, (variables) =>
          restored(variables, copies.shift() ?? before[0] ?? [], kept),
        );
        await setAll(scope, kept);
      });
    const title =
      kept.length > 1
        ? t('Wrote {count} {count:value|values} into Initial', { count: kept.length })
        : t('Wrote the value of “{name}” into Initial', { name: first.name });
    const description = secrets
      ? t(
          'Skipped {count} secret {count:variable|variables}: writing to the file would expose them.',
          { count: secrets },
        )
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
      title: t('Drop {count} Current {count:value|values}?', { count: values.length }),
      message: t('This machine will use Initial again.'),
      confirmLabel: t('Clear'),
      danger: true,
    });
    if (!ok) return;
  }
  await attempt(t("Couldn't clear the local value"), async () => {
    const dropped = await latest(scope, values);
    if (!dropped.length) return;
    await forgetAll(scope, dropped);
    const back = () => attempt(t("Couldn't undo"), () => setAll(scope, dropped));
    const title =
      values.length > 1
        ? t('Dropped {count} Current {count:value|values}', { count: values.length })
        : t('Dropped the Current value of “{name}”', { name: first.name });
    const description = secrets
      ? t('Kept {count} secret {count:variable|variables}.', { count: secrets })
      : undefined;
    undoable(title, back, { description });
  });
}
