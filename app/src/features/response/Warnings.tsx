import type { SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { vaultItemOf } from '@/state/vault';
import { Button } from '@/ui/Button';
import { LongText } from '@/ui/LongText';
import { Banner } from '@/ui/Notice';
import { declare } from './declare';

/** The number of declare buttons shown at once. Declare and send again to get the rest. */
const MOST = 3;
const LONG = 240;

/** Things to know about the send, and a button to declare each missing variable. */
export function Warnings({ id, report }: { id: string; report: SendReport }) {
  const { warnings, missingVariables } = report;
  if (!warnings.length) return null;
  return (
    <Banner
      kind="warn"
      actions={missingVariables.slice(0, MOST).map((name) => {
        const item = vaultItemOf(name);
        return (
          <Button key={name} size="sm" onClick={() => void declare(id, name)}>
            {item === null
              ? t('Set {name}', { name })
              : t('Fill in “{name}” in the vault', { name: item })}
          </Button>
        );
      })}
    >
      {[...new Set(warnings)].map((warning) => (
        <div key={warning}>
          <LongText text={sentence(warning)} limit={LONG} />
        </div>
      ))}
    </Banner>
  );
}
