import type { LocalValue, VariableDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { amendItem, docOf, editDoc } from '@/state/docs';
import { writeNow } from '@/state/later';
import { valueText } from '@/state/localValues';
import { confirm } from '@/ui/dialogs';
import { attempt } from './items';
import { undoable } from './undo';

/** The row in effect for a name, as the engine picks it: the last one not disabled. */
function placeOf(rows: VariableDoc[], name: string): number {
  const enabled = rows.findLastIndex((row) => row.name === name && row.enabled);
  return enabled >= 0 ? enabled : rows.findLastIndex((row) => row.name === name);
}

export interface Changeable {
  /** A Current value differing from Initial can be written to the file. */
  persist: LocalValue[];
  /** Every Current value can be removed. */
  reset: LocalValue[];
  /** The number of secret variables with a value, which are left alone. */
  secrets: number;
}

/** Which of this table's Current values can be written to the file or removed. */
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

/** Edits variables right in the file; an unsaved environment or collection is edited in its draft. */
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
 * The current values of the chosen variables. Users often type into Current and press the button at once, and
 * a script may change values while the confirmation is open, so the screen's copy is stale.
 */
async function latest(scope: string, values: LocalValue[]): Promise<LocalValue[]> {
  await writeNow();
  const names = new Set(values.map(({ name }) => name));
  const now = await call('variables.local', { scope });
  return now.filter(({ name, secret }) => names.has(name) && !secret);
}

/** Writes Current into Initial before removing Current, so the value is never only on screen. */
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
    // The file version, then the edited one if any: Initial can differ between the two.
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

/** Puts the Initial of the written variables back; rows the file did not have then are removed. */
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

/** Removes Current values to use Initial again. */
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
