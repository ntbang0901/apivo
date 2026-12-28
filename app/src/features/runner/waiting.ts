import type { Ask } from '@/engine/api';
import { t } from '@/i18n';
import { showAsks, useAsks } from '@/state/asks';
import { namedOr } from '@/ui/ItemName';
import { useRuns } from './runs';
import { showRun } from './tab';

/** Những câu mà các lần chạy này đang đợi người dùng trả lời. */
export function useWaiting(runs: number[]): Ask[] {
  const asks = useAsks(({ list }) => list);
  return asks.filter(({ run }) => run !== null && runs.includes(run));
}

const waitingNow = (): Ask[] => {
  const active = useRuns.getState().active.map(({ id }) => id);
  return useAsks.getState().list.filter(({ run }) => run !== null && active.includes(run));
};

export const isWaiting = (): boolean => waitingNow().length > 0;

/** Hiện lại câu hỏi đã cất đi, kèm khung kết quả của lần chạy đang đợi nó. */
export function answerWaiting(): void {
  const asks = waitingNow();
  const run = asks[0]?.run;
  if (run == null) return;
  showRun(run);
  showAsks(asks);
}

export function waitingWords({ about }: Ask): string {
  switch (about.type) {
    case 'questions':
      return t('Waiting for you to fill in “{name}”', {
        name: namedOr(about.request),
      });
    case 'unlock':
      return t('Waiting for you to unlock the vault');
    case 'signIn':
      return t('Waiting for you to sign in to “{name}”', { name: about.storeName });
    case 'script':
      return t('Waiting for you to let a script use the vault');
    case 'cookies':
      return t('Waiting for you to let a script read cookies');
  }
}
