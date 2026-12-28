import { Vault } from 'lucide-react';
import type { VaultSettings } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { openVault } from '@/state/vaultPage';
import { Button } from '@/ui/Button';
import { NumberField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { titleOf } from '../catalog';
import { FlagLine, Group, Line } from '../Line';
import { useTypedNumber } from '../useTypedNumber';

export function VaultPage() {
  const vault = useSettings((settings) => settings.vault);
  const change = (some: Partial<VaultSettings>) =>
    changeSettings({ vault: { ...useSettings.getState().vault, ...some } });
  const minutes = useTypedNumber(vault.lockAfterMin, (lockAfterMin) => change({ lockAfterMin }));
  const kept = useTypedNumber(vault.storeCacheMin, (storeCacheMin) => change({ storeCacheMin }));
  return (
    <>
      <Group title={t('Locking the vault')}>
        <Line
          of="vault.lockAfterMin"
          hint={t('Only applies when the vault has a password. 0 means never lock.')}
        >
          <NumberField
            label={titleOf('vault.lockAfterMin')}
            showLabel={false}
            unit={t('min')}
            placeholder={String(vault.lockAfterMin)}
            {...minutes}
          />
        </Line>
        <FlagLine
          of="vault.lockOnSleep"
          hint={t("You'll need to type the vault password again after waking the computer.")}
        />
      </Group>
      <Group title={t('External secret stores')}>
        <Line
          of="vault.storeCacheMin"
          hint={t(
            'Values stay in memory only, for up to 60 minutes. 0 fetches them again for every request.',
          )}
        >
          <NumberField
            label={titleOf('vault.storeCacheMin')}
            showLabel={false}
            unit={t('min')}
            max={60}
            placeholder={String(vault.storeCacheMin)}
            {...kept}
          />
        </Line>
      </Group>
      <Group title={t('Scripts')}>
        <Line
          of="vault.scripts"
          hint={t('When asked, you can allow once, always allow a collection, or deny.')}
        >
          <Segmented
            label={titleOf('vault.scripts')}
            value={vault.scripts}
            options={[
              { value: 'ask', label: t('Ask first') },
              { value: 'never', label: t('Always deny') },
            ]}
            onChange={(scripts) => change({ scripts })}
          />
        </Line>
      </Group>
      <div>
        <Button icon={Vault} onClick={() => openVault()}>
          {t('Open the vault')}
        </Button>
      </div>
    </>
  );
}
