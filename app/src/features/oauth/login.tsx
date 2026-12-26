import type { Compose, LoginView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { currentLanguage, sentence, t } from '@/i18n';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { type Ending, LoginDialog } from './LoginDialog';
import { cancelLogin, follow, forget, openLogin, showLogin, useLogins } from './logins';

/**
 * Lấy token mới. Kiểu cần người đăng nhập thì mở trình duyệt và một hộp thoại chờ. Không bao giờ ném
 * lỗi: lý do nằm trong `error`.
 */
export async function logIn(
  request: Compose,
  id: string = crypto.randomUUID(),
): Promise<LoginView> {
  follow(id);
  const from = document.activeElement;
  try {
    const begun = await call('login.begin', { login: id, request, language: currentLanguage() });
    if (begun.state !== 'waiting') return begun;
    if (!useLogins.getState().views[id]) showLogin(begun);
    if (begun.step) openLogin(id, begun.step);
    const ending = await openDialog<Ending>((close) => <LoginDialog id={id} close={close} />);
    if (ending === 'again') return logIn(request);
    if (ending) return ending;
    await cancelLogin(id);
    return ended(id, 'cancelled');
  } catch (error) {
    return ended(id, 'failed', errorMessage(error));
  } finally {
    forget(id);
    returnFocus(from);
  }
}

/** Nút đã mở hộp thoại còn khóa lúc hộp đóng, nên hộp không tự trả phím về đó được. */
function returnFocus(from: Element | null): void {
  requestAnimationFrame(() => {
    if (document.activeElement === document.body && from instanceof HTMLElement) from.focus();
  });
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

/** Cho nơi không có chỗ hiện lỗi. Trả về `true` khi đã có token. */
export async function logInOrTell(request: Compose): Promise<boolean> {
  const { state, error } = await logIn(request);
  if (state === 'failed') {
    toast(t('Chưa lấy được token'), {
      kind: 'error',
      description: error ? sentence(error) : undefined,
    });
  }
  return state === 'done';
}
