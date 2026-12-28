import { useState } from 'react';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { requestOf, retestRequest, useSends } from '@/state/send';
import { toast } from '@/ui/toast';

/** Có response để script đọc lại, và response đó là của chính request đang soạn. */
export const canRetest = (id: string): boolean =>
  requestOf(id) === id && Boolean(useSends.getState().reports[id]?.response);

/** Chạy lại script sau khi nhận với response đang hiện, để sửa test mà không phải gửi lại. */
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

/** Câu này phải đúng cả khi script tự gửi request khác. */
export const retestNote = (): string =>
  t(
    'Uses the response shown here without sending the request again. pm.sendRequest calls are still sent.',
  );
