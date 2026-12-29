import { detach, follow } from '@/features/parts/linked';
import { t } from '@/i18n';
import { useLinked } from '@/state/linked';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { partName } from './parts';

/** The original's file was removed outside the app, so the parts following it are empty. */
export function LostOrigin({ id }: { id: string }) {
  const linked = useLinked(id);
  if (!linked || linked.origin) return null;
  const parts = linked.own.map(partName).join(', ');
  return (
    <Banner
      kind="warn"
      actions={
        <>
          <Button size="sm" onClick={() => void follow(id)}>
            {t('Find another original…')}
          </Button>
          <Button size="sm" onClick={() => void detach(id)}>
            {t('Detach into its own request')}
          </Button>
        </>
      }
    >
      {t("Can't find the original this request follows.")}{' '}
      {parts
        ? t('Still here: {parts}. The other parts are empty.', { parts })
        : t('Nothing was written here, so this request is empty.')}
    </Banner>
  );
}
