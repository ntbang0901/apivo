import { detach, follow } from '@/features/parts/linked';
import { t } from '@/i18n';
import { useLinked } from '@/state/linked';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { partName } from './parts';

/** File của bản gốc đã mất từ bên ngoài app, nên những phần theo nó đang trống. */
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
            {t('Tìm bản gốc khác…')}
          </Button>
          <Button size="sm" onClick={() => void detach(id)}>
            {t('Tách thành request riêng')}
          </Button>
        </>
      }
    >
      {t('Không còn thấy bản gốc mà request này theo.')}{' '}
      {parts
        ? t('Phần viết riêng vẫn còn: {parts}. Các phần khác đang trống.', { parts })
        : t('Request này không có phần nào viết riêng, nên đang trống.')}
    </Banner>
  );
}
