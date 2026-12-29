import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useVault } from '@/state/vault';
import { attempt } from '../parts/items';

/** The user turned masking off in the console. The engine remembers it and forgets when the app closes. */
export const useUnmasked = (): boolean => useVault(({ state }) => state?.inConsole ?? false);

export async function showSecrets(on: boolean): Promise<void> {
  await attempt(t("Couldn't make the change"), () => call('vault.showInConsole', { on }));
}
