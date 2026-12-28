import {
  CircleCheck,
  CircleDashed,
  CirclePause,
  CircleSlash,
  CircleX,
  type LucideIcon,
  Send,
  TimerOff,
  Unplug,
} from 'lucide-react';
import type { RowOutcome, RunCounts, RunEntry, RunRow, RunSource } from '@/engine/api';
import { formatNumber, sentence, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import type { Tone } from '@/ui/Labels';

interface Words {
  label: string;
  tone: Tone;
  icon: LucideIcon;
}

/** Số request không đạt. */
export const badOf = ({ failed, errors }: RunCounts): number => failed + errors;

/** Lần chạy ra sao, bằng vài chữ, biểu tượng và màu. */
export function stateWords({ state, counts }: Pick<RunEntry, 'state' | 'counts'>): Words {
  const bad = badOf(counts);
  switch (state) {
    case 'running':
      return { label: t('Running'), tone: 'info', icon: CircleDashed };
    case 'stopped':
      return { label: t('Stopped'), tone: 'warn', icon: CirclePause };
    case 'stoppedOnFailure':
      return { label: t('Stopped on a failure'), tone: 'error', icon: CircleX };
    case 'timedOut':
      return { label: t('Stopped, out of time'), tone: 'error', icon: TimerOff };
    case 'interrupted':
      return { label: t('Interrupted'), tone: 'warn', icon: Unplug };
    case 'completed':
      if (bad) {
        return {
          label: t('{count} {count:request|requests} failed', { count: formatNumber(bad) }),
          tone: 'error',
          icon: CircleX,
        };
      }
      return counts.passed
        ? { label: t('All passed'), tone: 'ok', icon: CircleCheck }
        : { label: t('No tests'), tone: 'plain', icon: CircleSlash };
  }
}

export function outcomeWords(outcome: RowOutcome): Words {
  switch (outcome) {
    case 'passed':
      return { label: t('Passed'), tone: 'ok', icon: CircleCheck };
    case 'failed':
      return { label: t('Failed'), tone: 'error', icon: CircleX };
    case 'error':
      return { label: t('Send error'), tone: 'error', icon: Send };
    case 'skipped':
      return { label: t('Skipped'), tone: 'plain', icon: CircleSlash };
  }
}

/** Lỗi của app viết thường chữ đầu, còn tên phép kiểm tra là chữ của người dùng nên giữ nguyên. */
export const problemText = ({ outcome, problem }: Pick<RunRow, 'outcome' | 'problem'>): string =>
  outcome === 'error' ? sentence(problem ?? '') : (problem ?? '');

/** Đủ để lướt cả danh sách. Con số chính xác nằm trong chi tiết của dòng. */
export const roughMs = (ms: number): string => (ms < 1 ? '< 1 ms' : formatMs(Math.round(ms)));

export const sourceName = (source: RunSource): string =>
  ({ app: t('App'), cli: t('Command line'), newman: 'Newman', postman: 'Postman' })[source];
