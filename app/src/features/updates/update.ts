import { shownVersion } from '@/brand/name';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';
import { installUpdate, isSeen, reasonOf, restartToUpdate, useUpdates } from './state';

/** Tải và cài. Người dùng đã đi làm việc khác thì nhắc họ khi xong, còn đang nhìn thì khung tự nói. */
export async function update(): Promise<void> {
  await installUpdate();
  const { stage, news, problem } = useUpdates.getState();
  if (!news || isSeen()) return;
  if (stage === 'ready') {
    toast(t('{app} {version} đã sẵn sàng', { version: shownVersion(news.version) }), {
      kind: 'ok',
      action: { label: t('Mở lại ngay'), run: () => void restartToUpdate() },
    });
  } else if (problem) {
    toast(t('Chưa cập nhật được'), {
      kind: 'error',
      description: reasonOf(problem),
      action: { label: t('Thử lại'), run: () => void update() },
    });
  }
}
