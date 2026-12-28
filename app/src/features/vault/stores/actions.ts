import type { KeystoreReach, KeystoreView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withKeystore } from '@/state/keystore';
import { withVault } from '@/state/vault';
import { toast } from '@/ui/toast';
import { attempt } from '../../parts/items';
import { undoable } from '../../parts/undo';

/** Việc cần két mở và có khi cần đăng nhập. `undefined` khi người dùng không chịu làm một trong hai. */
export const withStore = <T>(work: () => Promise<T>): Promise<T | undefined> =>
  withKeystore(() => withVault(work));

/** Hỏng thì phần ruột ghi lại lý do và dòng của kho tự hiện nó, nên không báo thêm lần nữa. */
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

/** Xóa rồi còn đưa lại được tới lần mở app sau. */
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
