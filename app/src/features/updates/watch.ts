import { shownVersion } from '@/brand/name';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { toast } from '@/ui/toast';
import { openUpdate } from './open';
import { canUpdate, checkForUpdate, isSeen, useUpdates } from './state';

/** Let the app finish opening before using the network. */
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
    // Does not close itself: the user may not be looking.
    timeout: 0,
  });
  // Already reached the update panel another way, so this reminder is moot.
  const stop = useUpdates.subscribe(({ stage }) => {
    if (stage === 'found' || stage === 'checking') return;
    stop();
    dismiss();
  });
}

/**
 * Checks at startup then every few hours. A sleeping machine stops the page's clock, so returning after a
 * long time checks too. A failed automatic check stays silent: the user did not ask for it.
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
