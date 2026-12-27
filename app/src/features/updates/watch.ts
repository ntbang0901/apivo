import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { toast } from '@/ui/toast';
import { openUpdate } from './open';
import { canUpdate, checkForUpdate, useUpdates } from './state';

/** Để phần mở app chạy xong đã, rồi mới dùng tới mạng. */
const FIRST = 10_000;
const EVERY = 24 * 60 * 60 * 1000;

let told = '';

async function look(): Promise<void> {
  if (!useSettings.getState().checkUpdates) return;
  await checkForUpdate();
  const { stage, news } = useUpdates.getState();
  if (stage !== 'found' || !news || told === news.version) return;
  told = news.version;
  toast(t('Đã có {app} {version}', { version: news.version }), {
    action: { label: t('Xem có gì mới'), run: openUpdate },
  });
}

/** Hỏi lúc mở app rồi mỗi ngày một lần. Tự hỏi mà hỏng thì im lặng: người dùng không nhờ việc này. */
export function watchForUpdates(): () => void {
  if (!canUpdate()) return () => {};
  const quietly = () =>
    void look().then(() => {
      if (useUpdates.getState().problem) useUpdates.setState({ problem: null });
    });
  const first = setTimeout(quietly, FIRST);
  const again = setInterval(quietly, EVERY);
  return () => {
    clearTimeout(first);
    clearInterval(again);
  };
}
