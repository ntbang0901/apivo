import { useState } from 'react';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { sendAgain } from './sendAgain';

/** The server rejects a long-held value: the password was probably just changed in the store. */
export function StaleNotice({ id, report }: { id: string; report: SendReport }) {
  const [used, setUsed] = useState<string | null>(null);
  const { stale } = report;
  if (!stale.length || used === report.id) return null;
  const again = () => {
    setUsed(report.id);
    void sendAgain(id);
  };
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={again}>
          {t('Fetch a fresh value and send again')}
        </Button>
      }
    >
      {stale
        .map(({ name, age }) =>
          t('“{name}” was fetched from the store {count} {count:minute|minutes} ago', {
            name,
            count: Math.max(1, Math.round(age / 60_000)),
          }),
        )
        .join('. ')}
      {'. '}
      {t('The value in the store may have changed.')}
    </Banner>
  );
}
