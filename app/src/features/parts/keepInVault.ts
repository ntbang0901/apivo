import { t } from '@/i18n';
import { askForVaultItem, type VaultDraft, vaultPlace } from '@/state/vault';
import { toast } from '@/ui/toast';

/** Says it was stored and how to get it out, when the app cannot place the reference itself. */
export function tellKept(name: string, place = vaultPlace(name)): void {
  toast(t('Added “{name}” to the vault', { name }), {
    kind: 'ok',
    description: t('Write {place} where you need it.', { place }),
  });
}

/**
 * Stores a value read somewhere into the vault, for example a token in a response. Whether it was
 * stored: the person may think better of it.
 */
export async function keepInVault(draft: VaultDraft): Promise<boolean> {
  const name = await askForVaultItem(draft);
  if (name) tellKept(name);
  return Boolean(name);
}
