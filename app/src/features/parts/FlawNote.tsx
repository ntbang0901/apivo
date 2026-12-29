import type { Flaw } from '@/editor/flaws';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';

interface Props {
  /** Where the flaw is, when there are many lines. */
  place?: string;
  flaw: Flaw;
  onFix: (fixed: string) => void;
}

/** States the flaw and can fix it. Sending still works, since it is sometimes intended. */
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
