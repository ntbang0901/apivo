import type { BarredView, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { type FixStep, itemKindOf, type RowRedo } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { sendRequest } from '@/state/send';
import { openVault } from '@/state/vaultPage';
import { toastError } from '@/ui/toast';
import { allowHost } from '../parts/allowHost';
import { askToUnlock } from './unlock';

/** Máy nhận chưa có trong danh sách của mục thì gửi lại suông vẫn bị giữ, nên cho phép đứng trước. */
export function barredFixes(id: string, { error }: SendReport) {
  const barred = error?.barred;
  if (!barred) return [];
  const { name, host } = barred;
  return [
    {
      label: t('Cho phép {host} rồi gửi lại', { host }),
      primary: true,
      run: () => void allowAndSend(id, barred),
    },
    { label: t('Mở trong két'), run: () => openVault(name) },
  ];
}

async function allowAndSend(id: string, barred: BarredView): Promise<void> {
  if (!(await allowHost(barred))) return;
  try {
    const kind = docOf(id)?.doc.kind;
    // Loại khác HTTP gửi theo cách riêng của nó.
    if (kind && kind !== 'request') await itemKindOf(kind)?.go.run(id);
    else await sendRequest(id);
  } catch (error) {
    toastError(t('Chưa gửi được'), error);
  }
}

/** Cùng những cách sửa đó cho một dòng của lần chạy, kể cả request do script của dòng đó gửi. */
export function barredRowFixes(report: SendReport, { run }: RowRedo): FixStep[] {
  const { error, barred, lockedScript } = report;
  if (error?.kind === 'vaultLocked' || lockedScript) {
    const unlock = async () => {
      if ((await askToUnlock()) === true) await run();
    };
    const label = t('Mở khóa két rồi chạy lại dòng này');
    return [{ label, primary: true, run: () => void unlock() }];
  }
  const all = [error?.barred, ...barred].filter((one): one is BarredView => Boolean(one));
  const hosts = new Map(all.map((one) => [`${one.name} ${one.host}`, one]));
  const allow = [...hosts.values()].map((one) => ({
    label: t('Cho phép {host} rồi chạy lại dòng này', { host: one.host }),
    primary: true,
    run: () => void allowHost(one).then((isAllowed) => (isAllowed ? run() : undefined)),
  }));
  const [first] = all;
  if (!first) return [];
  return [...allow, { label: t('Mở trong két'), run: () => openVault(first.name) }];
}
