import type { Compose } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { composeOf } from '@/state/send';
import { activeEnvironment } from '@/state/variables';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { explain } from './notes';
import { CURL, choicesFor } from './state';

/** Chép lệnh cURL của một request, kể cả khi nó chưa mở. Bí mật không bao giờ đi kèm. */
export async function copyAsCurl(id: string): Promise<void> {
  const view = await attempt(t("Couldn't create the cURL command"), async () => {
    const request = composeOf(id) ?? (await savedCompose(id));
    return call('snippet.create', { request, ...choicesFor(CURL), secrets: false });
  });
  if (!view) return;
  if (view.blank) {
    toast(t('The request has no address yet, so there is no cURL command to copy'), {
      kind: 'warn',
    });
    return;
  }
  const { wrong, hidden, others } = explain(view.notes);
  const words = [...wrong, ...hidden, ...others].join(' ');
  await copyText(view.code, t('cURL command copied'), words);
}

async function savedCompose(id: string): Promise<Compose> {
  const { doc } = await call('item.read', { id });
  if (doc.kind !== 'request') throw new Error(t('Only requests can be written as cURL'));
  const { kind: _, ...request } = doc;
  const environment = activeEnvironment();
  return { doc: request, item: id, ...(environment ? { environment } : {}) };
}
