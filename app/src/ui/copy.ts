import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast, toastError } from './toast';

export async function copyText(
  text: string,
  what = t('Đã sao chép'),
  description = '',
): Promise<void> {
  try {
    await platform.copy(text);
    toast(what, { kind: 'ok', description: description || undefined });
  } catch (error) {
    toastError(t('Không sao chép được'), error);
  }
}
