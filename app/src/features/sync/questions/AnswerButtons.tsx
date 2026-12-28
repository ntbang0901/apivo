import type { AnswerWith } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';

interface Props {
  /** Có từ hai chỗ đụng nhau nên chọn được từng chỗ. */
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
        {canPick ? t('Dùng kết quả ghép') : t('Giữ bản đang dùng')}
      </Button>
      {canPick && (
        <Button key="mine" disabled={busy} onClick={() => onAnswer('mine')}>
          {t('Giữ hết bản đang dùng')}
        </Button>
      )}
      <Button key="theirs" disabled={busy} onClick={() => onAnswer('theirs')}>
        {canPick ? t('Lấy hết bản kia') : t('Lấy bản kia')}
      </Button>
      <Button key="merge" disabled={busy} onClick={onMerge}>
        {t('Ghép tay')}
      </Button>
      {canCopy && (
        <Button key="both" disabled={busy} onClick={() => onAnswer('both')}>
          {t('Giữ cả hai')}
        </Button>
      )}
    </>
  );
}
