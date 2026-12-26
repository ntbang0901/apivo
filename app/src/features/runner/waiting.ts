import type { Ask } from '@/engine/api';
import { t } from '@/i18n';
import { useAsks } from '@/state/asks';

/** Những câu mà các lần chạy này đang đợi người dùng trả lời. */
export function useWaiting(runs: number[]): Ask[] {
  const asks = useAsks(({ list }) => list);
  return asks.filter(({ run }) => run !== null && runs.includes(run));
}

export function waitingWords({ about }: Ask): string {
  switch (about.type) {
    case 'questions':
      return t('Đang chờ bạn điền câu hỏi của “{name}”', { name: about.request });
    case 'unlock':
      return t('Đang chờ bạn mở khóa két');
    case 'script':
      return t('Đang chờ bạn cho phép script dùng két');
  }
}
