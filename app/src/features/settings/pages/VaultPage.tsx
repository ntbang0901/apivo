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
      <Group title={t('Khóa két')}>
        <Line
          of="vault.lockAfterMin"
          hint={t('Chỉ có tác dụng khi két có mật khẩu. Để 0 là không tự khóa.')}
        >
          <NumberField
            label={titleOf('vault.lockAfterMin')}
            showLabel={false}
            unit={t('phút')}
            placeholder={String(vault.lockAfterMin)}
            {...minutes}
          />
        </Line>
        <FlagLine of="vault.lockOnSleep" hint={t('Mở máy ra thì phải gõ mật khẩu của két lại.')} />
      </Group>
      <Group title={t('Kho bí mật ngoài')}>
        <Line
          of="vault.storeCacheMin"
          hint={t(
            'Giá trị chỉ nằm trong bộ nhớ, tối đa 60 phút. Để 0 là mỗi request lấy lại từ kho.',
          )}
        >
          <NumberField
            label={titleOf('vault.storeCacheMin')}
            showLabel={false}
            unit={t('phút')}
            max={60}
            placeholder={String(vault.storeCacheMin)}
            {...kept}
          />
        </Line>
      </Group>
      <Group title={t('Script')}>
        <Line
          of="vault.scripts"
          hint={t(
            'Hỏi trước thì bạn chọn cho phép một lần, luôn cho phép với một collection, hoặc từ chối.',
          )}
        >
          <Segmented
            label={titleOf('vault.scripts')}
            value={vault.scripts}
            options={[
              { value: 'ask', label: t('Hỏi trước') },
              { value: 'never', label: t('Luôn từ chối') },
            ]}
            onChange={(scripts) => change({ scripts })}
          />
        </Line>
      </Group>
      <div>
        <Button icon={Vault} onClick={() => openVault()}>
          {t('Mở két bí mật')}
        </Button>
      </div>
    </>
  );
}
