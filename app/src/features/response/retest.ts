import { useState } from 'react';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { requestOf, retestRequest, useSends } from '@/state/send';
import { toast } from '@/ui/toast';

/** There is a response for the script to read, and it belongs to the request being edited. */
export const canRetest = (id: string): boolean =>
  requestOf(id) === id && Boolean(useSends.getState().reports[id]?.response);

/** Reruns the post-response script against the shown response, to fix tests without sending again. */
export async function retest(id: string): Promise<void> {
  const report = await attempt(t("Couldn't rerun the tests"), () => retestRequest(id));
  if (!report) return;
  const tests = report.tests.filter(({ state }) => state !== 'skipped');
  const passed = tests.filter(({ state }) => state === 'passed').length;
  const isGood = passed === tests.length && !report.scriptErrors.length;
  toast(
    tests.length
      ? t('Tests rerun: {passed}/{total} passed', { passed, total: tests.length })
      : t('Script rerun, it has no tests'),
    { kind: isGood ? 'ok' : 'warn' },
  );
}

export function useRetest(id: string) {
  const can = useSends(() => canRetest(id));
  const [busy, setBusy] = useState(false);
  const run = async () => {
    setBusy(true);
    await retest(id).finally(() => setBusy(false));
  };
  return { can, busy, run: () => void run() };
}

/** This sentence must hold even when the script sends other requests itself. */
export const retestNote = (): string =>
  t(
    'Uses the response shown here without sending the request again. pm.sendRequest calls are still sent.',
  );
