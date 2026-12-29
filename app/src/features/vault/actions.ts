import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withVault } from '@/state/vault';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { undoable } from '../parts/undo';
import { readValue } from '../parts/vaultValue';

/** `false` on failure, or when the vault is locked and the user does not unlock it. */
async function did(problem: string, work: () => Promise<unknown>): Promise<boolean> {
  const done = await attempt(problem, () =>
    withVault(async () => {
      await work();
      return true;
    }),
  );
  return done === true;
}

export async function removeItems(items: VaultItemView[]): Promise<boolean> {
  if (!items.length) return false;
  const ids = items.map(({ id }) => id);
  if (!(await did(t("Couldn't delete it"), () => call('vault.remove', { ids })))) return false;
  const [first] = items;
  undoable(
    items.length === 1 && first
      ? t('Deleted “{name}” from the vault', { name: first.name })
      : t('Deleted {count} {count:item|items} from the vault', { count: items.length }),
    () => did(t("Couldn't undo"), () => call('vault.restore', { ids })),
  );
  return true;
}

export async function setEnabled(item: VaultItemView, enabled: boolean): Promise<void> {
  await did(t("Couldn't make the change"), () => call('vault.change', { id: item.id, enabled }));
}

export async function copyValue(item: VaultItemView): Promise<void> {
  const value = await readValue(item);
  if (value !== null) {
    await copyText(value, t('Copied the value of “{name}”', { name: item.name }));
  }
}

export async function lockVault(): Promise<void> {
  if (await did(t("Couldn't lock the vault"), () => call('vault.lock')))
    toast(t('Vault locked'), { kind: 'ok' });
}
