import type { ServerStatus } from '@/engine/api';
import { t } from '@/i18n';
import { Card } from '../Parts';
import { agoOr } from '../words';
import { OFF_SITE } from './checks';
import { FreeDisk } from './Health';

/** The cards the overview adds for the owner. What is behind them is under Operations. */
export function Glance({ status }: { status: ServerStatus }) {
  const checks = status.checks.filter((check) => check.id !== OFF_SITE);
  return (
    <>
      <FreeDisk status={status} />
      <Card
        name={t('Last backup')}
        value={agoOr(status.backups.files[0]?.at ?? null, t('None yet'))}
      />
      <Card
        name={t('Last error')}
        value={agoOr(status.errors[0]?.at ?? null, t('None recently'))}
      />
      <Card
        name={t('Health checks')}
        value={t('{passed} of {count} passed', {
          passed: checks.filter((check) => check.ok).length,
          count: checks.length,
        })}
      />
    </>
  );
}
