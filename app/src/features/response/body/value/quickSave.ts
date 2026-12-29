import type { LocalValue, VisibleVariable } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { saveToVariable } from '@/features/parts/SaveValue';
import { looksSecret, soundsSecret } from '@/features/parts/secrets';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { declareVariable } from '@/state/keepVariable';
import { toastError } from '@/ui/toast';

/**
 * Saves straight into an existing variable, with undo. A secret-looking value for a non-secret variable goes
 * through the dialog, so a token does not become readable text.
 */
export async function keepInto(
  item: string,
  { scope, name, secret }: VisibleVariable,
  value: string,
): Promise<void> {
  if (!secret && (soundsSecret(name) || looksSecret(value))) {
    await saveToVariable({ id: item, name, value });
    return;
  }
  const isHere = whileHere();
  try {
    const before = (await call('variables.local', { scope })).find((one) => one.name === name);
    const hidden = before?.secret ? await call('variables.reveal', { scope, name }) : null;
    if (!isHere()) return;
    await declareVariable({ scope, name, value, secret });
    if (!isHere()) return;
    undoable(t('Saved to {{{name}}}', { name }), () => putBack(scope, name, before, hidden));
  } catch (error) {
    toastError(t("Couldn't save to the variable"), error);
  }
}

/** This machine's own value goes back. If there was none, remove it to use the file's value again. */
async function putBack(
  scope: string,
  name: string,
  before: LocalValue | undefined,
  hidden: string | null,
): Promise<void> {
  try {
    if (before?.removed) {
      const values = [{ name, value: null, removed: true }];
      await call('variables.setAll', { scope, values });
    } else if (before && (!before.secret || hidden !== null)) {
      const value = before.secret ? hidden : before.value;
      await call('variables.set', { scope, name, value, secret: before.secret });
    } else await call('variables.forget', { scope, name });
  } catch (error) {
    toastError(t("Couldn't undo"), error);
  }
}
