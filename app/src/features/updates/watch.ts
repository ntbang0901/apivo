import { shownVersion } from '@/brand/name';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { toast } from '@/ui/toast';
import { openUpdate } from './open';
import { canUpdate, checkForUpdate, isSeen, useUpdates } from './state';

/** Để phần mở app chạy xong đã, rồi mới dùng tới mạng. */
const FIRST = 5000;
const EVERY = 4 * 60 * 60 * 1000;

let told = '';

async function look(): Promise<void> {
  if (!useSettings.getState().checkUpdates) return;
  await checkForUpdate();
  const { stage, news } = useUpdates.getState();
  if (stage !== 'found' || !news || told === news.version) return;
  told = news.version;
  if (isSeen()) return;
  const version = shownVersion(news.version);
  const dismiss = toast(t('{app} {version} is available', { version }), {
    action: { label: t('Update'), run: openUpdate },
    // Không tự tắt: người dùng có thể đang không nhìn màn hình.
    timeout: 0,
  });
  // Đã tự tìm tới khung cập nhật bằng đường khác thì lời nhắc này hết việc.
  const stop = useUpdates.subscribe(({ stage }) => {
    if (stage === 'found' || stage === 'checking') return;
    stop();
    dismiss();
  });
}

/**
 * Hỏi lúc mở app rồi vài giờ một lần. Máy ngủ thì đồng hồ của trang cũng đứng, nên quay lại cửa sổ sau
 * một lúc lâu cũng hỏi. Tự hỏi mà hỏng thì im lặng: người dùng không nhờ việc này.
 */
export function watchForUpdates(): () => void {
  if (!canUpdate()) return () => {};
  let last = Date.now();
  const quietly = () => {
    last = Date.now();
    void look().then(() => {
      if (useUpdates.getState().problem) useUpdates.setState({ problem: null });
    });
  };
  const returned = () => {
    if (Date.now() - last >= EVERY) quietly();
  };
  const first = setTimeout(quietly, FIRST);
  const again = setInterval(quietly, EVERY);
  window.addEventListener('focus', returned);
  return () => {
    clearTimeout(first);
    clearInterval(again);
    window.removeEventListener('focus', returned);
  };
}
