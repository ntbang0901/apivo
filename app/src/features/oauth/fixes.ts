import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { composeOf, sendRequest } from '@/state/send';
import { toastError } from '@/ui/toast';
import { logInOrTell } from './login';

/** Request chưa gửi được vì chưa có token: đăng nhập ngay từ chỗ báo lỗi, rồi gửi lại. */
export function tokenFixes(id: string, { error }: SendReport) {
  if (error?.kind === 'loginNeeded') {
    return [{ label: t('Đăng nhập rồi gửi lại'), primary: true, run: () => void logInAndSend(id) }];
  }
  if (error?.kind === 'token') {
    return [{ label: t('Xem trong console'), run: () => showArea('drawer', 'console') }];
  }
  return [];
}

async function logInAndSend(id: string): Promise<void> {
  const request = composeOf(id);
  if (!request || !(await logInOrTell(request))) return;
  try {
    await sendRequest(id);
  } catch (error) {
    toastError(t('Chưa gửi được'), error);
  }
}
