import { create } from 'zustand';
import type { CommandLineInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';

interface State {
  /** `undefined` until asked, `null` when this build ships no command. */
  info: CommandLineInfo | null | undefined;
  isBusy: boolean;
}

/**
 * The terminal's `s1post` command. Each query starts the user's shell, so the answer is kept until they ask
 * again.
 */
export const useCommandLine = create<State>(() => ({ info: undefined, isBusy: false }));

type Method = 'commandLine.info' | 'commandLine.install' | 'commandLine.remove';

/** `false` when it could not be done and the reason was reported. */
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

export const check = () => work('commandLine.info', t("Couldn't ask your terminal"));

export async function install(): Promise<void> {
  if (!(await work('commandLine.install', t("Couldn't install the {cli} command")))) return;
  if (!useCommandLine.getState().info?.reachable) return;
  toast(t('The {cli} command is installed'), {
    kind: 'ok',
    description: t('Open a new terminal and type {cli}.'),
  });
}

export async function remove(): Promise<void> {
  if (await work('commandLine.remove', t("Couldn't remove the {cli} command")))
    undoable(t('The {cli} command is removed'), install);
}
