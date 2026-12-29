import { platform } from '@/platform';
import { sayGoodbye } from './farewell';
import { writeAgain, writeNow } from './later';
import { stopReceiving } from './send';

/** After too long it quits anyway: an app that cannot close is worse than losing the last few words. */
const LIMIT = 3000;

const tidying: (() => Promise<unknown>)[] = [];

/** Cleanup that must finish before the window closes or is redrawn. */
export function beforeLeaving(task: () => Promise<unknown>): void {
  tidying.push(task);
}

const tidy = () => Promise.all([stopReceiving(), ...tidying.map((task) => task().catch(() => {}))]);

const saveAll = () =>
  Promise.race([
    Promise.all([writeNow(), tidy()]).then(() => {}),
    new Promise<void>((done) => setTimeout(done, LIMIT)),
  ]);

function hurry(): void {
  writeAgain();
  void tidy();
}

/** Redraws from scratch without losing anything: tabs, layout and unsaved text are written first. */
export async function reloadWindow(): Promise<void> {
  await saveAll();
  platform.reload();
}

/** What was just typed and still waiting is written before the app quits. */
export function saveBeforeLeaving(): void {
  platform.onClosing(async () => {
    await Promise.all([saveAll(), sayGoodbye()]);
  });
  // Reloading or closing a browser tab, nobody waits for the app to finish writing.
  window.addEventListener('pagehide', hurry);
  // Quitting from the Dock or shutting down gives no warning, so leaving the window writes at once.
  window.addEventListener('blur', () => void writeNow());
}
