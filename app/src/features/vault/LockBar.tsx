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

/** Dải đầu trang két: đang xem gì, két đang mở hay khóa, và những việc với mật khẩu. */
export function LockBar() {
  const state = useVault((vault) => vault.state);
  const view = useVaultView(({ view }) => view);
  return (
    <header className={styles.bar}>
      <Segmented
        label={t('Phần của két')}
        value={view}
        options={[
          { value: 'items', label: t('Các mục') },
          { value: 'stores', label: t('Kho ngoài§phần') },
          { value: 'grants', label: t('Quyền của script') },
        ]}
        onChange={(view) => useVaultView.setState({ view })}
      />
      <span className={styles.space} />
      {state && <State {...state} />}
      <Menu align="end" items={menu}>
        <Button size="sm" icon={KeyRound} disabled={!state}>
          {t('Mật khẩu')}
        </Button>
      </Menu>
    </header>
  );
}

function State({ password, locked }: { password: boolean; locked: boolean }) {
  const { lockAfterMin } = useSettings((settings) => settings.vault);
  if (!password) return <StateText text={t('Chưa đặt mật khẩu, két tự mở cùng app')} />;
  if (locked) {
    return (
      <>
        <StateText icon={Lock} text={t('Két đang khóa')} />
        <Button size="sm" variant="primary" icon={LockOpen} onClick={() => void askToUnlock()}>
          {t('Mở khóa')}
        </Button>
      </>
    );
  }
  const text =
    lockAfterMin > 0
      ? t('Đang mở, tự khóa sau {count} phút không dùng', { count: lockAfterMin })
      : t('Đang mở§két');
  return (
    <>
      <StateText icon={LockOpen} text={text} />
      <Button size="sm" icon={Lock} onClick={() => void lockVault()}>
        {t('Khóa ngay')}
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
      label: password ? t('Đổi mật khẩu…') : t('Đặt mật khẩu…'),
      icon: KeyRound,
      onSelect: () => void changePassword(),
    },
    password && {
      label: recovery ? t('Tạo mã khôi phục mới…') : t('Tạo mã khôi phục…'),
      icon: RotateCcw,
      onSelect: () => void renewCode(),
    },
    password && {
      label: t('Bỏ mật khẩu…'),
      icon: ShieldOff,
      onSelect: () => void removePassword(),
    },
    '-',
    { label: t('Cài đặt của két'), icon: Settings, onSelect: () => openSettings('vault') },
    {
      label: t('Đặt lại két…'),
      icon: TriangleAlert,
      danger: true,
      onSelect: () => void resetVault(),
    },
  ];
}
