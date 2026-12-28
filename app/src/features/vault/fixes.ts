import type { BarredView, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import type { FixStep, RowRedo } from '@/shell/registry';
import { openVault } from '@/state/vaultPage';
import { allowHost } from '../parts/allowHost';
import { sendAgain } from '../parts/sendAgain';
import { askToUnlock } from './unlock';

/** Máy nhận chưa có trong danh sách của mục thì gửi lại suông vẫn bị giữ, nên cho phép đứng trước. */
export function barredFixes(id: string, { error }: SendReport) {
  const barred = error?.barred;
  if (!barred) return [];
  const { name, host } = barred;
  return [
    {
      label: t('Allow {host} and send again', { host }),
      primary: true,
      run: () => void allowAndSend(id, barred),
    },
    { label: t('Open in the vault'), run: () => openVault(name) },
  ];
}

async function allowAndSend(id: string, barred: BarredView): Promise<void> {
  if (await allowHost(barred)) await sendAgain(id);
}

/** Cùng những cách sửa đó cho một dòng của lần chạy, kể cả request do script của dòng đó gửi. */
export function barredRowFixes(report: SendReport, { run }: RowRedo): FixStep[] {
  const { error, barred, lockedScript } = report;
  if (error?.kind === 'vaultLocked' || lockedScript) {
    const unlock = async () => {
      if ((await askToUnlock()) === true) await run();
    };
    const label = t('Unlock the vault and rerun this row');
    return [{ label, primary: true, run: () => void unlock() }];
  }
  const all = [error?.barred, ...barred].filter((one): one is BarredView => Boolean(one));
  const hosts = new Map(all.map((one) => [`${one.name} ${one.host}`, one]));
  const allow = [...hosts.values()].map((one) => ({
    label: t('Allow {host} and rerun this row', { host: one.host }),
    primary: true,
    run: () => void allowHost(one).then((isAllowed) => (isAllowed ? run() : undefined)),
  }));
  const [first] = all;
  if (!first) return [];
  return [...allow, { label: t('Open in the vault'), run: () => openVault(first.name) }];
}
