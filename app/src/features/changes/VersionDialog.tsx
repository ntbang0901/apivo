import { ExternalLink, RotateCcw } from 'lucide-react';
import { useState } from 'react';
import type { PartChange, ShownVersion } from '@/engine/api';
import { call } from '@/engine/client';
import { DiffView } from '@/features/parts/changes/DiffView';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { partName } from '@/shell/partNames';
import { Safe } from '@/shell/Safe';
import { activeItem, openItem } from '@/state/tabs';
import { nodeOf, useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { restoreItem } from './actions';
import styles from './changes.module.css';
import { useStamp } from './state';
import { momentOf } from './VersionHead';

export interface Picked {
  item: string;
  name: string;
  reference: string;
  at: number;
  /** What changed since the previous version. */
  parts: PartChange[];
}

export function openVersion(picked: Picked): void {
  void openDialog((close) => <VersionDialog {...picked} close={() => close()} />);
}

type Against = 'now' | 'before';

/** A version of an item, beside the previous one or the current one. */
function VersionDialog({
  item,
  name,
  reference,
  at,
  parts,
  close,
}: Picked & { close: () => void }) {
  const [wanted, setWanted] = useState<Against | null>(null);
  const [reveal, setReveal] = useState(false);
  const stamp = useStamp();
  const { value, problem } = useRefreshed(`${item} ${reference} ${reveal} ${stamp}`, () =>
    call('change.show', { item, reference, reveal }),
  );
  const kept = value?.after ?? value?.before ?? null;
  const isSame = value !== null && value.current !== null && kept !== null && !value.since.length;
  const isElsewhere = useTree(() => nodeOf(item)) !== undefined && activeItem() !== item;
  // When it equals the current one, comparing with current shows nothing.
  const against = wanted ?? (value?.current && !isSame ? 'now' : 'before');
  const restore = async (only?: string[]) => {
    if (await restoreItem(item, reference, only)) close();
  };
  return (
    <Dialog
      title={t('{name}, {when}', { name: namedOr(name), when: momentOf(at) })}
      size="full"
      flush
      onClose={close}
      extra={
        <>
          {isElsewhere && (
            <Button
              size="sm"
              icon={ExternalLink}
              onClick={() => {
                close();
                openItem(item);
              }}
            >
              {t('Open')}
            </Button>
          )}
          <fieldset className={styles.against}>
            <legend className="sr-only">{t('Compare with')}</legend>
            {(['before', 'now'] as const).map((one) => (
              <label key={one}>
                <input
                  type="radio"
                  name="against"
                  checked={against === one}
                  disabled={one === 'now' && value?.current === null}
                  onChange={() => setWanted(one)}
                />
                {one === 'before' ? t('What this version changed') : t('How it differs from now')}
              </label>
            ))}
          </fieldset>
          {(value?.hidden || reveal) && (
            <label className={styles.check}>
              <input type="checkbox" checked={reveal} onChange={() => setReveal(!reveal)} />
              {t('Show secret values')}
            </label>
          )}
        </>
      }
      submitLabel={value?.current === null ? t('Bring back') : t('Restore this version')}
      submitDisabled={value === null || isSame}
      onSubmit={() => void restore()}
    >
      <div className={styles.shown}>
        {problem && <Banner kind="error">{problem}</Banner>}
        {isSame && <Banner kind="info">{t('The current content is exactly this version.')}</Banner>}
        {value && (
          <Safe place="version">
            <Shown
              value={value}
              against={against}
              parts={parts}
              onRestore={(part) => void restore([part])}
            />
          </Safe>
        )}
      </div>
    </Dialog>
  );
}

interface ShownProps {
  value: ShownVersion;
  against: Against;
  parts: PartChange[];
  onRestore: (part: string) => void;
}

function Shown({ value, against, parts, onRestore }: ShownProps) {
  const then = value.after ?? value.before ?? '';
  if (against === 'before' || value.current === null) {
    return (
      <DiffView
        parts={parts}
        before={{ title: t('Before this version'), text: value.before ?? '' }}
        after={{ title: t('This version'), text: value.after ?? '' }}
      />
    );
  }
  return (
    <DiffView
      parts={value.since}
      before={{ title: t('This version'), text: then }}
      after={{ title: t('Current'), text: value.current }}
      partAction={(part) => (
        <IconButton
          label={t('Restore only {part} from this version', { part: partName(part) })}
          icon={RotateCcw}
          size="sm"
          onClick={() => onRestore(part)}
        />
      )}
    />
  );
}
