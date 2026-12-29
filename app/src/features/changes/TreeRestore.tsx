import type { TreeStep, TreeStepKind } from '@/engine/api';
import { call } from '@/engine/client';
import { describePart } from '@/features/parts/changes/describe';
import { historyMoved } from '@/features/parts/historyStamp';
import { attempt } from '@/features/parts/items';
import { ShowMore, useFirst } from '@/features/parts/ShowMore';
import { saveFirst } from '@/features/parts/saveFirst';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import styles from './changes.module.css';
import { momentOf } from './VersionHead';

const STEPS: Record<TreeStepKind, () => string> = {
  bringBack: () => t('Bring back'),
  revert: () => t('Restore'),
  remove: () => t('Move to trash'),
};

interface Props {
  /** A collection or folder. */
  id: string;
  name: string;
  reference: string;
  at: number;
}

export function restoreTree(props: Props): void {
  void openDialog((close) => <TreeRestore {...props} close={() => close()} />);
}

/** Previews what will change before taking the whole tree back to a point. */
function TreeRestore({ id, name, reference, at, close }: Props & { close: () => void }) {
  const { value: steps, problem } = useLoaded(reference, () =>
    call('change.preview', { id, reference }),
  );
  const apply = async () => {
    close();
    const why = t(
      'Saving first puts the current version in the history too, so you can always come back to it.',
    );
    if (!(await saveFirst([id], why))) return;
    const done = await attempt(t('Could not restore'), () =>
      call('change.restoreTree', { id, reference }),
    );
    if (!done) return;
    historyMoved();
    toast(
      t('Restored {count} {count:item|items} to {when}', {
        count: done.changed,
        when: momentOf(at),
      }),
      {
        kind: 'ok',
      },
    );
  };
  return (
    <Dialog
      title={t('Restore “{name}” to {when}', { name: namedOr(name), when: momentOf(at) })}
      description={t(
        'Everything inside goes back to how it was then. Things created later move to the trash, and the current versions stay in the history.',
      )}
      size="md"
      submitLabel={t('Restore')}
      submitDisabled={!steps?.length}
      onClose={close}
      onSubmit={() => void apply()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {steps && !steps.length && (
        <p className={styles.quiet}>{t('It is already exactly as it was then.')}</p>
      )}
      {steps && steps.length > 0 && <Steps steps={steps} />}
    </Dialog>
  );
}

function Steps({ steps }: { steps: TreeStep[] }) {
  const { first, left, showMore } = useFirst(steps, 200);
  return (
    <>
      <ul className={styles.steps} aria-label={t('What will change')}>
        {first.map((step) => (
          <li key={step.item}>
            <span className={styles.step} data-step={step.step}>
              {STEPS[step.step]()}
            </span>
            <ItemIcon node={{ id: step.item, kind: step.kind, method: step.method, color: null }} />
            <span className={styles.name}>
              <ItemName name={step.name} />
            </span>
            {step.parts.length > 0 && (
              <span className={styles.quiet}>{step.parts.map(describePart).join(', ')}</span>
            )}
          </li>
        ))}
      </ul>
      <ShowMore left={left} onClick={showMore} />
    </>
  );
}
