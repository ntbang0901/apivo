import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Banner } from '@/ui/Notice';

/** Nói rõ body đang hiện không phải là toàn bộ. */
export function CutNotice({ response }: { response: NonNullable<SendReport['response']> }) {
  const { cut, size } = response;
  if (!cut) return null;
  const values = { size: formatBytes(size), reason: cut.reason };
  return (
    <Banner kind={cut.by === 'stopped' ? 'info' : 'warn'}>
      {cut.by === 'stopped'
        ? t('Bạn đã dừng nhận ở {size}. Phần sau đó không có trong response này.', values)
        : t('Chỉ nhận được {size} rồi dừng: {reason}', values)}
    </Banner>
  );
}
