import { t } from '@/i18n';
import { itemKindOf } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { sendRequest } from '@/state/send';
import { toastError } from '@/ui/toast';

/** Sends again according to the item kind: gRPC and WebSocket send their own way. */
export async function sendAgain(id: string): Promise<void> {
  try {
    const kind = docOf(id)?.doc.kind;
    if (kind && kind !== 'request') await itemKindOf(kind)?.go.run(id);
    else await sendRequest(id);
  } catch (error) {
    toastError(t("Couldn't send"), error);
  }
}
