import { call } from '@/engine/client';
import { t } from '@/i18n';
import { useVault } from '@/state/vault';
import { attempt } from '../parts/items';

/** Người dùng đã tắt che trong console. Phần ruột nhớ, và quên khi app đóng. */
export const useUnmasked = (): boolean => useVault(({ state }) => state?.inConsole ?? false);

export async function showSecrets(on: boolean): Promise<void> {
  await attempt(t('Chưa đổi được'), () => call('vault.showInConsole', { on }));
}
