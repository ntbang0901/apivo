import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';

interface Props {
  message: string;
  isLoading?: boolean;
  onRetry?: (() => void) | undefined;
  /** The engine has let go of this content, so reading it again is pointless and only sending again helps. */
  onResend?: (() => void) | undefined;
}

/** The content could not be read from the engine. */
export function LoadFailed({ message, isLoading = false, onRetry, onResend }: Props) {
  const act = onResend ?? onRetry;
  return (
    <Banner
      kind={onRetry ? 'error' : 'warn'}
      actions={
        act && (
          <Button size="sm" busy={isLoading} onClick={act}>
            {onResend ? t('Send again') : t('Try again')}
          </Button>
        )
      }
    >
      {message}
    </Banner>
  );
}
