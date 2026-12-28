import {
  Download,
  KeyRound,
  Link2,
  Lock,
  LockOpen,
  Plus,
  RotateCcw,
  ShieldCheck,
  Upload,
  Vault,
} from 'lucide-react';
import { focusedText } from '@/editor/focused';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { setSignInPrompt } from '@/state/keystore';
import { setVaultPrompts, useVault } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { lockVault } from './actions';
import { listenForAsks } from './asks';
import { BarredNotice } from './BarredNotice';
import { exportVault } from './ExportDialog';
import { barredFixes, barredRowFixes } from './fixes';
import { importVault } from './ImportDialog';
import { addItem } from './ItemDialog';
import { keepSelected } from './keep';
import { changePassword } from './password';
import { forgetValues } from './stores/actions';
import { keystoreFixes, keystoreRowFixes, openStores } from './stores/fixes';
import { StaleValues } from './stores/StaleValues';
import { addStore } from './stores/StoreDialog';
import { listenForSignIns, signIn } from './stores/signIn';
import { askToUnlock } from './unlock';
import { VaultStatus } from './VaultStatus';
import { VaultLabel, VaultTab } from './VaultTab';
import { vietnamese } from './vietnamese';
import { useVaultView } from './view';

setVaultPrompts({ unlock: async () => (await askToUnlock()) === true, add: addItem });
setSignInPrompt(signIn);
listenForAsks();
listenForSignIns();

const stateNow = () => useVault.getState().state;

export const vault: Feature = {
  id: 'vault',
  vietnamese,
  tabs: [{ type: 'vault', component: VaultTab, label: VaultLabel, name: () => t('Vault') }],
  status: [
    { id: 'vault', title: () => t('Vault'), side: 'right', order: 20, component: VaultStatus },
  ],
  textActions: [
    {
      id: 'vault',
      order: 20,
      title: () => t('Move to the vault…'),
      icon: Vault,
      run: keepSelected,
    },
  ],
  responseNotices: [
    { id: 'vault', order: 30, component: BarredNotice },
    { id: 'keystore', order: 31, component: StaleValues },
  ],
  sendFixes: [
    { id: 'vault', order: 20, steps: barredFixes, rowSteps: barredRowFixes },
    { id: 'keystore', order: 21, steps: keystoreFixes, rowSteps: keystoreRowFixes },
  ],
  commands: [
    {
      id: 'vault.open',
      title: () => t('Open the vault'),
      icon: Vault,
      menu: ['view', 330],
      run: () => openVault(),
    },
    { id: 'vault.add', title: () => t('Add to the vault'), icon: Plus, run: () => addItem() },
    {
      id: 'keystore.add',
      title: () => t('Connect an external secret store…'),
      icon: Link2,
      run: async () => {
        openStores();
        await addStore();
      },
    },
    {
      id: 'keystore.open',
      title: () => t('Open external secret stores'),
      icon: Vault,
      run: openStores,
    },
    {
      id: 'keystore.forget',
      title: () => t('Fetch all values from external stores again'),
      icon: RotateCcw,
      run: () => forgetValues(),
    },
    {
      id: 'vault.keep',
      title: () => t('Move the selected text to the vault'),
      icon: Vault,
      enabled: () => Boolean(focusedText()?.selected()),
      run: () => {
        const text = focusedText();
        if (text) return keepSelected(text);
      },
    },
    {
      id: 'vault.lock',
      title: () => t('Lock the vault now'),
      icon: Lock,
      enabled: () => stateNow()?.password === true && !stateNow()?.locked,
      run: lockVault,
    },
    {
      id: 'vault.unlock',
      title: () => t('Unlock the vault'),
      icon: LockOpen,
      enabled: () => stateNow()?.locked === true,
      run: () => askToUnlock(),
    },
    {
      id: 'vault.password',
      title: () =>
        stateNow()?.password ? t('Change the vault password') : t('Set a vault password'),
      icon: KeyRound,
      run: () => changePassword(),
    },
    {
      id: 'vault.grants',
      title: () => t('Show script access to the vault'),
      icon: ShieldCheck,
      run: () => {
        useVaultView.setState({ view: 'grants' });
        openVault();
      },
    },
    { id: 'vault.import', title: () => t('Import into the vault'), icon: Upload, run: importVault },
    {
      id: 'vault.export',
      title: () => t('Export the vault'),
      icon: Download,
      run: () => exportVault(),
    },
  ],
};
