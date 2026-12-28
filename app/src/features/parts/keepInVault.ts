import { t } from '@/i18n';
import { askForVaultItem, type VaultDraft, vaultPlace } from '@/state/vault';
import { toast } from '@/ui/toast';

/** Báo đã cất và chỉ cách lấy ra, khi app không tự đặt được chỗ lấy vào đâu. */
export function tellKept(name: string, place = vaultPlace(name)): void {
  toast(t('Added “{name}” to the vault', { name }), {
    kind: 'ok',
    description: t('Write {place} where you need it.', { place }),
  });
}

/** Cất vào két một giá trị đọc được ở đâu đó, ví dụ token trong response. */
export async function keepInVault(draft: VaultDraft): Promise<void> {
  const name = await askForVaultItem(draft);
  if (name) tellKept(name);
}
