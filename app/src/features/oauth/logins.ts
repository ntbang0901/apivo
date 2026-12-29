import { create } from 'zustand';
import type { LoginStep, LoginView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from '@/state/events';
import { toast, toastError } from '@/ui/toast';

/** Sign-ins this window started that are still pending. */
export const useLogins = create<{ views: Record<string, LoginView> }>(() => ({ views: {} }));

/** The event can arrive before `login.begin` even answers, so the name is recorded before calling. */
const mine = new Set<string>();

export function follow(id: string): void {
  mine.add(id);
}

export function forget(id: string): void {
  mine.delete(id);
  useLogins.setState(({ views: { [id]: _, ...views } }) => ({ views }));
}

export const showLogin = (view: LoginView): void =>
  useLogins.setState(({ views }) => ({ views: { ...views, [view.id]: view } }));

onEngine('loginChanged', ({ login }) => {
  if (!mine.has(login.id)) return;
  const before = useLogins.getState().views[login.id];
  // The next step does not repeat what to do, while the dialog still needs it to draw.
  showLogin({ ...login, step: login.step ?? before?.step ?? null });
});

export const cancelLogin = (login: string): Promise<unknown> => call('login.cancel', { login });

export const answerLogin = (login: string, address: string): Promise<null> =>
  call('login.answer', { login, address });

/** Opens the sign-in page. With a device code the user opens it, since they often use another device. */
export function openLogin(id: string, step: LoginStep): void {
  if (step.type !== 'browser') return;
  const { url, callback, listens } = step;
  if (listens || !platform.openAuthWindow) {
    openPage(url);
    return;
  }
  platform.openAuthWindow({ url, callback }).then(
    // An unusable address makes the engine report why on this very sign-in.
    (address) => {
      if (address) answerLogin(id, address).catch(() => {});
    },
    (error) => toastError(t("Couldn't open the sign-in window"), error),
  );
}

/** The address may come from a server, so only web pages are accepted. */
export function openPage(url: string): void {
  if (!/^https?:\/\//i.test(url)) {
    toast(t("Couldn't open the browser"), { kind: 'error', description: url });
    return;
  }
  platform.openExternal(url).catch((error) => toastError(t("Couldn't open the browser"), error));
}
