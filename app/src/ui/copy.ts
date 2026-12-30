import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast, toastError } from './toast';

/** Whether the text got to the clipboard. */
export async function copyText(
  text: string,
  what = t('Copied'),
  description = '',
): Promise<boolean> {
  try {
    await platform.copy(text);
    toast(what, { kind: 'ok', description: description || undefined });
    return true;
  } catch (error) {
    toastError(t("Couldn't copy"), error);
    return false;
  }
}
