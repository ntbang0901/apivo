import type { BarredView, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { itemKindOf } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { sendRequest } from '@/state/send';
import { openVault } from '@/state/vaultPage';
import { toastError } from '@/ui/toast';
import { allowHost } from '../parts/allowHost';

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
