import type { KeystoreFailure, SendReport } from '@/engine/api';
import { sendAgain } from '@/features/parts/sendAgain';
import { t } from '@/i18n';
import type { FixStep, RowRedo } from '@/shell/registry';
import { readKeystores, useKeystores } from '@/state/keystore';
import { readVault, useVault } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { toastError } from '@/ui/toast';
import { editItem } from '../ItemDialog';
import { useVaultView } from '../view';
import { signIn } from './signIn';

export function openStores(): void {
  useVaultView.setState({ view: 'stores' });
  openVault();
}

async function editByName(name: string): Promise<void> {
  await readVault();
  const item = useVault.getState().items?.find((one) => one.name === name);
  // The item was renamed or deleted since the send.
  if (item) await editItem(item, 0);
  else openVault();
}

/** The error only gives the store name, since the message is for users to read. */
async function signInByName(name: string): Promise<boolean> {
  await readKeystores();
  const store = useKeystores.getState().list?.find((one) => one.name === name);
  if (store) return signIn(store.id);
  openStores();
  return false;
}

function steps(
  { error }: SendReport,
  again: { label: string; run: () => Promise<unknown> },
): FixStep[] {
  const failure: KeystoreFailure | null = error?.keystore ?? null;
  if (!error || !failure) return [];
  const open = { label: t('Open the store'), run: openStores };
  if (error.kind === 'keystoreSignIn') {
    const retry = async () => {
      try {
        if (await signInByName(failure.store)) await again.run();
      } catch (problem) {
        toastError(t("Couldn't send"), problem);
      }
    };
    return [{ label: again.label, primary: true, run: () => void retry() }, open];
  }
  return [{ label: t('Fix the location'), run: () => void editByName(failure.item) }, open];
}

export const keystoreFixes = (id: string, report: SendReport): FixStep[] =>
  steps(report, { label: t('Sign in and send again'), run: () => sendAgain(id) });

export const keystoreRowFixes = (report: SendReport, { run }: RowRedo): FixStep[] =>
  steps(report, { label: t('Sign in and rerun this row'), run });
