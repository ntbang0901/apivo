import type { Flaw } from '@/editor/flaws';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';

interface Props {
  /** Chỗ hỏng nằm ở đâu, khi có nhiều dòng. */
  place?: string;
  flaw: Flaw;
  onFix: (fixed: string) => void;
}

/** Nói rõ chỗ hỏng và sửa hộ được. Vẫn gửi được bình thường, vì có khi người dùng cố ý. */
export function FlawNote({ place, flaw: { text, fixed }, onFix }: Props) {
  return (
    <Banner
      kind="warn"
      actions={
        fixed !== null && (
          <Button size="sm" onClick={() => onFix(fixed)}>
            {t('Fix it')}
          </Button>
        )
      }
    >
      {place && `${place}: `}
      {text}
    </Banner>
  );
}
