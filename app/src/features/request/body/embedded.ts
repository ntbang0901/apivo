import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { toast } from '@/ui/toast';
import { attempt } from '../../parts/items';

/** Ghi ra máy một file mà nội dung nằm ngay trong request. */
export async function saveEmbedded(name: string, content: string): Promise<void> {
  await attempt(t('Chưa lưu được file'), async () => {
    const path = await platform.pickSavePath({ title: t('Lưu file ra máy'), name });
    if (!path) return;
    await call('request.saveFile', { path, content });
    toast(t('Đã lưu file'), {
      kind: 'ok',
      description: path,
      action: { label: t('Hiện file'), run: () => void platform.reveal(path) },
    });
  });
}
