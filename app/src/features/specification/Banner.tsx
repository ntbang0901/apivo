import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { openCompare } from './actions';
import { useSpecState } from './SpecSection';

/** Says a linked file is no longer what the collection last took from. */
export function ChangedBanner({ id }: { id: string }) {
  const { value } = useSpecState(id);
  if (!value?.changed) return null;
  return (
    <Banner
      actions={
        <Button size="sm" onClick={() => void openCompare(id)}>
          {t('Review§changes')}
        </Button>
      }
    >
      {t('The specification changed.')}
    </Banner>
  );
}
