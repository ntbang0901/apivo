import { t } from '@/i18n';
import { itemKindOf } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { sendRequest } from '@/state/send';
import { toastError } from '@/ui/toast';

/** Gửi lại đúng loại của mục: gRPC và WebSocket gửi theo cách riêng của chúng. */
export async function sendAgain(id: string): Promise<void> {
  try {
    const kind = docOf(id)?.doc.kind;
    if (kind && kind !== 'request') await itemKindOf(kind)?.go.run(id);
    else await sendRequest(id);
  } catch (error) {
    toastError(t("Couldn't send"), error);
  }
}
