import { Download, KeyRound, Lock, LockOpen, Plus, ShieldCheck, Upload, Vault } from 'lucide-react';
import { focusedText } from '@/editor/focused';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { setVaultPrompts, useVault } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { lockVault } from './actions';
import { listenForAsks } from './asks';
import { BarredNotice } from './BarredNotice';
import { exportVault } from './ExportDialog';
import { english } from './english';
import { barredFixes, barredRowFixes } from './fixes';
import { importVault } from './ImportDialog';
import { addItem } from './ItemDialog';
import { keepSelected } from './keep';
import { changePassword } from './password';
import { askToUnlock } from './unlock';
import { VaultStatus } from './VaultStatus';
import { VaultLabel, VaultTab } from './VaultTab';
import { useVaultView } from './view';

setVaultPrompts({ unlock: async () => (await askToUnlock()) === true, add: addItem });
listenForAsks();

const stateNow = () => useVault.getState().state;

export const vault: Feature = {
  id: 'vault',
  english,
  tabs: [{ type: 'vault', component: VaultTab, label: VaultLabel, name: () => t('Két bí mật') }],
  status: [
    { id: 'vault', title: () => t('Két bí mật'), side: 'right', order: 20, component: VaultStatus },
  ],
  textActions: [
    { id: 'vault', order: 20, title: () => t('Cất vào két…'), icon: Vault, run: keepSelected },
  ],
  responseNotices: [{ id: 'vault', order: 30, component: BarredNotice }],
  sendFixes: [{ id: 'vault', order: 20, steps: barredFixes, rowSteps: barredRowFixes }],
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
      enabled: () => Boolean(focusedText()?.selected()),
      run: () => {
        const text = focusedText();
        if (text) return keepSelected(text);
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
