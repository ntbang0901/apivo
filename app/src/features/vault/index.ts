import { Download, KeyRound, Lock, LockOpen, Plus, ShieldCheck, Upload, Vault } from 'lucide-react';
import { lastSelected, runTextAction, type TextAction } from '@/editor/textActions';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { setVaultPrompts, useVault, vaultPlace } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { lockVault } from './actions';
import { listenForAsks } from './asks';
import { BarredNotice } from './BarredNotice';
import { exportVault } from './ExportDialog';
import { english } from './english';
import { importVault } from './ImportDialog';
import { addItem } from './ItemDialog';
import { changePassword } from './password';
import { askToUnlock } from './unlock';
import { VaultStatus } from './VaultStatus';
import { VaultLabel, VaultTab } from './VaultTab';
import { useVaultView } from './view';

/** Cất đoạn đang chọn, trả về chỗ lấy nó ra để đặt vào đúng chỗ cũ. */
const keep: TextAction = {
  id: 'vault',
  order: 10,
  title: () => t('Cất vào két…'),
  icon: Vault,
  run: async (text) => {
    const name = await addItem({ value: text });
    return name && vaultPlace(name);
  },
};

setVaultPrompts({ unlock: () => askToUnlock(), add: addItem });
listenForAsks();

const stateNow = () => useVault.getState().state;

export const vault: Feature = {
  id: 'vault',
  english,
  tabs: [{ type: 'vault', component: VaultTab, label: VaultLabel, name: () => t('Két bí mật') }],
  status: [
    { id: 'vault', title: () => t('Két bí mật'), side: 'left', order: 35, component: VaultStatus },
  ],
  textActions: [keep],
  responseNotices: [{ id: 'vault', order: 30, component: BarredNotice }],
  commands: [
    {
      id: 'vault.open',
      title: () => t('Mở két bí mật'),
      icon: Vault,
      menu: ['view', 330],
      run: () => openVault(),
    },
    { id: 'vault.add', title: () => t('Thêm vào két'), icon: Plus, run: () => addItem() },
    {
      id: 'vault.keep',
      title: () => t('Cất chữ đang chọn vào két'),
      icon: Vault,
      enabled: () => lastSelected() !== null,
      run: async () => {
        const selected = lastSelected();
        if (selected) await runTextAction(keep, selected);
      },
    },
    {
      id: 'vault.lock',
      title: () => t('Khóa két ngay'),
      icon: Lock,
      enabled: () => stateNow()?.password === true && !stateNow()?.locked,
      run: lockVault,
    },
    {
      id: 'vault.unlock',
      title: () => t('Mở khóa két'),
      icon: LockOpen,
      enabled: () => stateNow()?.locked === true,
      run: () => askToUnlock(),
    },
    {
      id: 'vault.password',
      title: () => (stateNow()?.password ? t('Đổi mật khẩu của két') : t('Đặt mật khẩu cho két')),
      icon: KeyRound,
      run: () => changePassword(),
    },
    {
      id: 'vault.grants',
      title: () => t('Xem quyền dùng két của script'),
      icon: ShieldCheck,
      run: () => {
        useVaultView.setState({ view: 'grants' });
        openVault();
      },
    },
    { id: 'vault.import', title: () => t('Nhập vào két'), icon: Upload, run: importVault },
    { id: 'vault.export', title: () => t('Xuất két'), icon: Download, run: () => exportVault() },
  ],
};
