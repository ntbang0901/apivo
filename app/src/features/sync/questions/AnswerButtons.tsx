import type { AnswerWith } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';

interface Props {
  /** With two or more clashing places each can be chosen. */
  canPick: boolean;
  canCopy: boolean;
  busy: boolean;
  onAnswer: (take: AnswerWith) => void;
  onApply: () => void;
  onMerge: () => void;
}

export function AnswerButtons({ canPick, canCopy, busy, onAnswer, onApply, onMerge }: Props) {
  return (
    <>
      <Button
        key="main"
        variant="primary"
        busy={busy}
        data-first-focus
        onClick={canPick ? onApply : () => onAnswer('mine')}
      >
        {canPick ? t('Use merge result') : t('Keep current')}
      </Button>
      {canPick && (
        <Button key="mine" disabled={busy} onClick={() => onAnswer('mine')}>
          {t('Keep all current')}
        </Button>
      )}
      <Button key="theirs" disabled={busy} onClick={() => onAnswer('theirs')}>
        {canPick ? t('Use all other') : t('Use other')}
      </Button>
      <Button key="merge" disabled={busy} onClick={onMerge}>
        {t('Merge manually')}
      </Button>
      {canCopy && (
        <Button key="both" disabled={busy} onClick={() => onAnswer('both')}>
          {t('Keep both')}
        </Button>
      )}
    </>
  );
}
