import type { Compose, LoginView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { currentLanguage, sentence, t } from '@/i18n';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { keepFocus } from './focus';
import { type Ending, LoginDialog } from './LoginDialog';
import { cancelLogin, follow, forget, openLogin, showLogin, useLogins } from './logins';

/**
 * Gets a new token. Methods needing a person open the browser and a waiting dialog. Never throws: the reason
 * is in `error`.
 */
export async function logIn(
  request: Compose,
  id: string = crypto.randomUUID(),
): Promise<LoginView> {
  follow(id);
  const returnFocus = keepFocus();
  try {
    const begun = await call('login.begin', { login: id, request, language: currentLanguage() });
    if (begun.state !== 'waiting') return begun;
    if (!useLogins.getState().views[id]) showLogin(begun);
    if (begun.step) openLogin(id, begun.step);
    const ending = await openDialog<Ending>((close) => <LoginDialog id={id} close={close} />);
    if (ending === 'again') return logIn(request);
    if (ending) return ending;
    // The dialog is closed so nothing needs reporting: on timeout the engine stops by itself too.
    await cancelLogin(id).catch(() => {});
    return ended(id, 'cancelled');
  } catch (error) {
    return ended(id, 'failed', errorMessage(error));
  } finally {
    forget(id);
    returnFocus();
  }
}

const ended = (id: string, state: LoginView['state'], error: string | null = null): LoginView => ({
  id,
  state,
  error,
  step: null,
  until: null,
  notice: null,
  token: null,
});

/** For places with nowhere to show errors. Returns `true` once there is a token. */
export async function logInOrTell(request: Compose): Promise<boolean> {
  const { state, error } = await logIn(request);
  if (state === 'failed') {
    toast(t("Couldn't get a token"), {
      kind: 'error',
      description: error ? sentence(error) : undefined,
    });
  }
  return state === 'done';
}
