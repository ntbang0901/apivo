import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast } from '@/ui/toast';
import { attempt } from '../items';

/** Writes to disk a file whose content is inside the request. */
export async function saveEmbedded(name: string, content: string): Promise<void> {
  await attempt(t("Couldn't save the file"), async () => {
    const path = await platform.pickSavePath({ title: t('Save the file to this machine'), name });
    if (!path) return;
    await call('request.saveFile', { path, content });
    toast(t('File saved'), {
      kind: 'ok',
      description: path,
      action: { label: t('Show file'), run: () => void platform.reveal(path) },
    });
  });
}
