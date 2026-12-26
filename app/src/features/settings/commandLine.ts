import { create } from 'zustand';
import type { CommandLineInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';

interface State {
  /** `undefined` khi chưa hỏi xong, `null` khi bản này không kèm lệnh. */
  info: CommandLineInfo | null | undefined;
  isBusy: boolean;
}

/**
 * Lệnh `s1post` của terminal. Mỗi lần hỏi là một lần khởi động shell của người dùng, nên câu trả lời
 * được giữ lại tới khi họ bấm hỏi lại.
 */
export const useCommandLine = create<State>(() => ({ info: undefined, isBusy: false }));

type Method = 'commandLine.info' | 'commandLine.install' | 'commandLine.remove';

/** `false` khi không làm được, và đã báo lý do. */
async function work(method: Method, problem: string): Promise<boolean> {
  useCommandLine.setState({ isBusy: true });
  try {
    useCommandLine.setState({ info: await call(method) });
    return true;
  } catch (error) {
    toastError(problem, error);
    return false;
  } finally {
    useCommandLine.setState({ isBusy: false });
  }
}

export const check = () => work('commandLine.info', t('Chưa hỏi được terminal'));

export async function install(): Promise<void> {
  if (!(await work('commandLine.install', t('Chưa cài được lệnh s1post')))) return;
  if (!useCommandLine.getState().info?.reachable) return;
  toast(t('Đã cài lệnh s1post'), {
    kind: 'ok',
    description: t('Mở một terminal mới rồi gõ s1post.'),
  });
}

export async function remove(): Promise<void> {
  if (await work('commandLine.remove', t('Chưa gỡ được lệnh s1post')))
    undoable(t('Đã gỡ lệnh s1post'), install);
}
