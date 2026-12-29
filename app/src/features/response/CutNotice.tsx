import type { SendReport } from '@/engine/api';
import { fromEngine, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Banner } from '@/ui/Notice';

/** Says clearly that the body shown is not the whole. */
export function CutNotice({ response }: { response: NonNullable<SendReport['response']> }) {
  const { cut, size } = response;
  if (!cut) return null;
  const values = { size: formatBytes(size), reason: fromEngine(cut.reason) };
  return (
    <Banner kind={cut.by === 'stopped' ? 'info' : 'warn'}>
      {cut.by === 'stopped'
        ? t('You stopped at {size}. Anything after that is not in this response.', values)
        : t('Only {size} arrived before it stopped: {reason}', values)}
    </Banner>
  );
}
