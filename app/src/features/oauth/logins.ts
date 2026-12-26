import { create } from 'zustand';
import type { LoginStep, LoginView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from '@/state/events';
import { toast, toastError } from '@/ui/toast';

/** Các lần đăng nhập đang chờ mà cửa sổ này mở. */
export const useLogins = create<{ views: Record<string, LoginView> }>(() => ({ views: {} }));

/** Tin có thể tới trước cả câu trả lời của `login.begin`, nên phải ghi tên trước khi gọi. */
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
  // Bước sau không nhắc lại việc phải làm, mà hộp thoại vẫn cần nó để vẽ.
  showLogin({ ...login, step: login.step ?? before?.step ?? null });
});

/** Lỗi khi hủy không đáng báo: quá giờ thì phần ruột cũng tự thôi. */
export const cancelLogin = (login: string): Promise<unknown> =>
  call('login.cancel', { login }).catch(() => {});

export const answerLogin = (login: string, address: string): Promise<null> =>
  call('login.answer', { login, address });

/** Mở trang đăng nhập. Mã thiết bị thì để người dùng tự mở, vì họ hay dùng máy khác. */
export function openLogin(id: string, step: LoginStep): void {
  if (step.type !== 'browser') return;
  const { url, callback, listens } = step;
  if (listens || !platform.openAuthWindow) {
    openPage(url);
    return;
  }
  platform.openAuthWindow({ url, callback }).then(
    // Địa chỉ không dùng được thì phần ruột báo lý do vào chính lần đăng nhập này.
    (address) => {
      if (address) answerLogin(id, address).catch(() => {});
    },
    (error) => toastError(t('Chưa mở được cửa sổ đăng nhập'), error),
  );
}

/** Địa chỉ có thể do server gửi tới, nên chỉ nhận trang web. */
export function openPage(url: string): void {
  if (!/^https?:\/\//i.test(url)) {
    toast(t('Chưa mở được trình duyệt'), { kind: 'error', description: url });
    return;
  }
  platform.openExternal(url).catch((error) => toastError(t('Chưa mở được trình duyệt'), error));
}
