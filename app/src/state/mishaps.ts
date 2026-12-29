import { APP_NAME, shownVersion } from '@/brand/name';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { useSession } from './session';

/** Beyond this the error is reproducing itself and more entries tell nothing. */
const LIMIT = 40;
/** One broken spot often brings several errors, while the user only needs to hear once. */
const PAUSE = 5000;

/** Writes an error into the app log. `place` is the broken part, for example `tab:item`. */
export function report(place: string, error: unknown): void {
  const { name, message, stack = '' } = error instanceof Error ? error : new Error(String(error));
  // If it cannot be written there is nowhere left to report.
  call('app.report', { place, name, message, stack }).catch(() => {});
}

/** Shows the user the log file, to view or attach to a bug report. */
export function showLog(): void {
  const { app } = useSession.getState();
  if (app) void platform.reveal(app.logFile);
}

/** Copies what a bug report needs, written for a GitHub issue, so always in English. */
export async function copyDiagnostics(): Promise<void> {
  const { version, system, desktop, log } = await call('app.diagnostics', {});
  const { innerWidth, innerHeight, devicePixelRatio } = window;
  const facts = [
    `- ${APP_NAME}: ${shownVersion(version)}`,
    `- System: ${system}`,
    desktop && `- Desktop: ${desktop}`,
    `- Web view: ${navigator.userAgent}`,
    `- Window: ${innerWidth}x${innerHeight}, scale ${devicePixelRatio}`,
  ];
  const text = `${facts.filter(Boolean).join('\n')}\n\n\`\`\`text\n${log}\n\`\`\`\n`;
  await copyText(
    text,
    t('Diagnostics copied'),
    t(
      'Includes the app version, operating system and app log. Requests, addresses and folders are left out.',
    ),
  );
}

/**
 * An uncaught error still has to reach the user, or the pressed button just stays silent. Returns the stop
 * function.
 */
export function watchMishaps(): () => void {
  const seen = new Set<string>();
  let quietUntil = 0;

  const receive = (error: unknown) => {
    const key = String(error);
    if (!seen.has(key) && seen.size < LIMIT) {
      seen.add(key);
      report('window', error);
    }
    if (performance.now() < quietUntil) return;
    quietUntil = performance.now() + PAUSE;
    tell(error);
  };
  const onError = ({ error, message }: ErrorEvent) => {
    // The browser only says it postponed measuring to the next frame; nothing is broken.
    if (!message.startsWith('ResizeObserver loop')) receive(error ?? message);
  };
  const onRejection = ({ reason }: PromiseRejectionEvent) => receive(reason);
  window.addEventListener('error', onError);
  window.addEventListener('unhandledrejection', onRejection);
  return () => {
    window.removeEventListener('error', onError);
    window.removeEventListener('unhandledrejection', onRejection);
  };
}

function tell(error: unknown): void {
  // The engine's words are written for users, JavaScript's are not.
  const isReadable = error instanceof EngineError;
  toast(isReadable ? t("That didn't work") : t('The app ran into an error'), {
    kind: 'error',
    description: isReadable
      ? errorMessage(error)
      : t('What you just did may not have finished. Details are in the app log.'),
    action: { label: t('Show log'), run: showLog },
  });
}
