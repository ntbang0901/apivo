import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { FixStep, RowRedo } from '@/shell/registry';
import { composeOf, sendRequest } from '@/state/send';
import { toastError } from '@/ui/toast';
import { logInOrTell } from './login';

/** The request cannot be sent without a token: sign in from the error itself, then send again. */
export function tokenFixes(id: string, { error }: SendReport) {
  if (error?.kind === 'loginNeeded') {
    return [
      { label: t('Sign in and send again'), primary: true, run: () => void logInAndSend(id) },
    ];
  }
  if (error?.kind === 'token') {
    return [{ label: t('Show in console'), run: () => showArea('drawer', 'console') }];
  }
  return [];
}

async function logInAndSend(id: string): Promise<void> {
  const request = composeOf(id);
  if (!request || !(await logInOrTell(request))) return;
  try {
    await sendRequest(id);
  } catch (error) {
    toastError(t("Couldn't send"), error);
  }
}

/** The same for one row of a run: the token is taken in the run's environment, then run again. */
export function tokenRowFixes({ error }: SendReport, { compose, run }: RowRedo): FixStep[] {
  if (error?.kind !== 'loginNeeded') return [];
  const logInAndRun = async () => {
    try {
      if (await logInOrTell(await compose())) await run();
    } catch (error) {
      toastError(t("Couldn't start the run"), error);
    }
  };
  const label = t('Sign in and rerun this row');
  return [{ label, primary: true, run: () => void logInAndRun() }];
}
