import type { KeystoreReach, KeystoreView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withKeystore } from '@/state/keystore';
import { withVault } from '@/state/vault';
import { toast } from '@/ui/toast';
import { attempt } from '../../parts/items';
import { undoable } from '../../parts/undo';

/** Work needing the vault open and sometimes a sign-in. `undefined` when the user declines either. */
export const withStore = <T>(work: () => Promise<T>): Promise<T | undefined> =>
  withKeystore(() => withVault(work));

/** On failure the engine records why and the store's row shows it, so do not report again. */
export async function checkStore(store: KeystoreView): Promise<KeystoreReach | null> {
  const reach = await withVault(() => call('keystore.check', { id: store.id })).catch(() => null);
  return reach ?? null;
}

export async function forgetValues(store?: KeystoreView): Promise<void> {
  const done = await attempt(t("Couldn't do that"), async () => {
    await call('keystore.forget', store ? { id: store.id } : {});
    return true;
  });
  if (done) {
    toast(t('The next send fetches a fresh value from the store'), { kind: 'ok' });
  }
}

export async function signOut(store: KeystoreView): Promise<void> {
  await attempt(t("Couldn't sign out"), () =>
    withVault(() => call('keystore.signOut', { id: store.id })),
  );
}

/** Deleted ones can be brought back until the app next starts. */
export async function removeStore(store: KeystoreView): Promise<void> {
  const { id, name, items } = store;
  const done = await attempt(t("Couldn't delete it"), () =>
    withVault(async () => {
      await call('keystore.remove', { id });
      return true;
    }),
  );
  if (!done) return;
  undoable(
    t('Deleted store “{name}”', { name }),
    () => attempt(t("Couldn't undo"), () => call('keystore.restore', { id })),
    {
      description: items
        ? t(
            "{count} {count:item|items} in the vault came from this store and can't be used for now.",
            { count: items },
          )
        : undefined,
    },
  );
}
