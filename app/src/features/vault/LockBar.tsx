import {
  KeyRound,
  Lock,
  LockOpen,
  type LucideIcon,
  RotateCcw,
  Settings,
  ShieldOff,
  TriangleAlert,
} from 'lucide-react';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { useVault } from '@/state/vault';
import { Button } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Segmented } from '@/ui/Toggle';
import { lockVault } from './actions';
import { changePassword, removePassword, renewCode } from './password';
import { resetVault } from './reset';
import { askToUnlock } from './unlock';
import styles from './VaultTab.module.css';
import { useVaultView } from './view';

/** The strip atop the vault page: what is shown, whether the vault is locked, and password actions. */
export function LockBar() {
  const state = useVault((vault) => vault.state);
  const view = useVaultView(({ view }) => view);
  return (
    <header className={styles.bar}>
      <Segmented
        label={t('Vault section')}
        value={view}
        options={[
          { value: 'items', label: t('Items') },
          { value: 'stores', label: t('External stores') },
          { value: 'grants', label: t('Script access') },
        ]}
        onChange={(view) => useVaultView.setState({ view })}
      />
      <div className={styles.lock}>
        {state && <State {...state} />}
        <Menu align="end" items={menu}>
          <Button size="sm" icon={KeyRound} disabled={!state}>
            {t('Password')}
          </Button>
        </Menu>
      </div>
    </header>
  );
}

function State({ password, locked }: { password: boolean; locked: boolean }) {
  const { lockAfterMin } = useSettings((settings) => settings.vault);
  if (!password) return <StateText text={t('No password set, the vault opens with the app')} />;
  if (locked) {
    return (
      <>
        <StateText icon={Lock} text={t('The vault is locked')} />
        <Button size="sm" variant="primary" icon={LockOpen} onClick={() => void askToUnlock()}>
          {t('Unlock')}
        </Button>
      </>
    );
  }
  const text =
    lockAfterMin > 0
      ? t('Unlocked, locks after {count} {count:minute|minutes} without use', {
          count: lockAfterMin,
        })
      : t('Unlocked');
  return (
    <>
      <StateText icon={LockOpen} text={text} />
      <Button size="sm" icon={Lock} onClick={() => void lockVault()}>
        {t('Lock now')}
      </Button>
    </>
  );
}

function StateText({ icon: Icon, text }: { icon?: LucideIcon; text: string }) {
  return (
    <span className={styles.state} title={text}>
      {Icon && <Icon size={13} aria-hidden />}
      <span className={styles.stateText}>{text}</span>
    </span>
  );
}

function menu(): MenuEntry[] {
  const { password = false, recovery = false } = useVault.getState().state ?? {};
  return [
    {
      label: password ? t('Change password…') : t('Set a password…'),
      icon: KeyRound,
      onSelect: () => void changePassword(),
    },
    password && {
      label: recovery ? t('Create a new recovery code…') : t('Create a recovery code…'),
      icon: RotateCcw,
      onSelect: () => void renewCode(),
    },
    password && {
      label: t('Remove password…'),
      icon: ShieldOff,
      onSelect: () => void removePassword(),
    },
    '-',
    { label: t('Vault settings'), icon: Settings, onSelect: () => openSettings('vault') },
    {
      label: t('Reset the vault…'),
      icon: TriangleAlert,
      danger: true,
      onSelect: () => void resetVault(),
    },
  ];
}
