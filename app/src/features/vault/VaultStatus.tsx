import { Lock, LockOpen } from 'lucide-react';
import { useEffect } from 'react';
import { t } from '@/i18n';
import { StatusButton } from '@/shell/StatusButton';
import { useShortcut } from '@/shell/shortcuts';
import { useTabs } from '@/state/tabs';
import { readVault, useVault } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { lockVault } from './actions';
import { askToUnlock } from './unlock';

export function VaultStatus() {
  const state = useVault((vault) => vault.state);
  const isOpen = useTabs(({ active }) => active?.type === 'vault');
  const isRead = state !== null;
  useEffect(() => {
    if (!isRead) void readVault();
  }, [isRead]);
  return (
    <>
      <StatusButton
        title={t('Open the vault')}
        shortcut={useShortcut('vault.open')}
        active={isOpen}
        onClick={() => openVault()}
      >
        {t('Vault')}
      </StatusButton>
      {state?.password &&
        (state.locked ? (
          <StatusButton
            icon={Lock}
            title={t('The vault is locked. Select to unlock.')}
            onClick={() => void askToUnlock()}
          />
        ) : (
          <StatusButton
            icon={LockOpen}
            title={t('Lock the vault now')}
            onClick={() => void lockVault()}
          />
        ))}
    </>
  );
}
