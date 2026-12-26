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
  const report = await attempt(t('Chưa chạy lại được test'), () => retestRequest(id));
  if (!report) return;
  const tests = report.tests.filter(({ state }) => state !== 'skipped');
  const passed = tests.filter(({ state }) => state === 'passed').length;
  const isGood = passed === tests.length && !report.scriptErrors.length;
  toast(
    tests.length
      ? t('Đã chạy lại test: {passed}/{total} đạt', { passed, total: tests.length })
      : t('Đã chạy lại script, không có phép kiểm tra nào'),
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
  t('Dùng lại response đang hiện, không gửi lại request. Lệnh pm.sendRequest vẫn gửi thật.');
