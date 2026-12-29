import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { openQuestions } from './QuestionDialog';
import { useSync } from './state';

/**
 * The notice on top of the editor when the open item has places two machines both edited. Sending still
 * works.
 */
export function QuestionNotice({ id }: { id: string }) {
  const isAsked = useSync(({ state }) => state?.asking.includes(id) ?? false);
  if (!isAsked) return null;
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={() => void openQuestions(id)}>
          {t('Review')}
        </Button>
      }
    >
      {t(
        'This was edited on two machines at the same time. The file keeps one version until you choose.',
      )}
    </Banner>
  );
}
