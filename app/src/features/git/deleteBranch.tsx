/** Deletes a branch: asks when something would be lost or a remote copy exists, then offers undo. */
import { useState } from 'react';
import { call } from '@/engine/client';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { during } from './actions';
import styles from './git.module.css';

interface Loss {
  unmerged: boolean;
  unmergedWithRemote: boolean;
  upstream: string | null;
}

/** Commits that only this undo brings back get longer than the usual few seconds. */
const LOST_FOR = 30_000;

const failed = () => t('Could not delete the branch');

/** `true` once the branch is deleted. */
export async function deleteBranch(name: string): Promise<boolean> {
  const loss = await during('branch', failed(), () => call('git.branchLoss', { name }));
  if (!loss) return false;
  const { upstream, unmerged } = loss.value;
  let remote = false;
  if (unmerged || upstream) {
    const choice = await openDialog<boolean>((close) => (
      <ConfirmDelete name={name} loss={loss.value} close={close} />
    ));
    if (choice === undefined) return false;
    remote = choice;
  }
  const gone = await during('branch', failed(), (job) =>
    call('git.deleteBranch', { name, remote, job }),
  );
  if (!gone) return false;
  const isLost = remote ? loss.value.unmergedWithRemote : unmerged;
  undoable(
    t('Deleted branch {name}', { name }),
    () =>
      during('branch', t('Could not restore the branch'), (job) =>
        call('git.restoreBranch', { name, job, ...gone.value }),
      ),
    { timeout: isLost ? LOST_FOR : undefined },
  );
  return true;
}

interface Props {
  name: string;
  loss: Loss;
  /** `true` also deletes the branch on the remote. No argument means cancelled. */
  close: (remote?: boolean) => void;
}

function ConfirmDelete({ name, loss, close }: Props) {
  const [remote, setRemote] = useState(false);
  const isLost = remote ? loss.unmergedWithRemote : loss.unmerged;
  return (
    <Dialog
      title={t('Delete branch {name}?', { name })}
      submitLabel={t('Delete branch')}
      danger
      onClose={() => close()}
      onSubmit={() => close(remote)}
    >
      {/* Both stay laid out, so ticking the box does not move it from under the pointer. */}
      <div className={styles.either}>
        {(loss.unmerged || loss.unmergedWithRemote) && (
          <div data-off={!isLost || undefined}>
            <Banner kind="warn">
              {t(
                'This branch has commits that are not merged anywhere. After deleting it, only Undo brings them back.',
              )}
            </Banner>
          </div>
        )}
        {!(loss.unmerged && loss.unmergedWithRemote) && (
          <p data-off={isLost || undefined}>
            {t('Its commits are still on another branch or tag.')}
          </p>
        )}
      </div>
      {loss.upstream && (
        <Checkbox
          label={t('Also delete {branch} on the remote, for everyone', { branch: loss.upstream })}
          checked={remote}
          onChange={setRemote}
        />
      )}
    </Dialog>
  );
}
