import { useState } from 'react';
import type { Needs } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Environments, missingEnvironments } from './Environments';
import styles from './transfer.module.css';

/** Whether the user needs to know or choose anything before pasting from another workspace. */
export const mustAsk = (needs: Needs): boolean =>
  missingEnvironments(needs).length > 0 || needs.unsaved.length > 0;

/** Returns the environments copied along, or `undefined` when the user changes their mind. */
export const askBeforePaste = (needs: Needs): Promise<string[] | undefined> =>
  openDialog<string[]>((close) => <PasteDialog needs={needs} close={close} />);

const SHOWN = 5;

const quoted = (names: string[]) =>
  names
    .slice(0, SHOWN)
    .map((name) => `“${name}”`)
    .join(', ') + (names.length > SHOWN ? '…' : '');

function PasteDialog({ needs, close }: { needs: Needs; close: (ids?: string[]) => void }) {
  const [chosen, setChosen] = useState(() => missingEnvironments(needs).map(({ id }) => id));
  const { unsaved } = needs;
  return (
    <Dialog
      title={t('Paste from another workspace')}
      description={
        missingEnvironments(needs).length > 0 &&
        t("What you're pasting uses environments this workspace doesn't have.")
      }
      submitLabel={t('Paste')}
      onClose={() => close()}
      onSubmit={() => close(chosen)}
    >
      {unsaved.length > 0 && (
        <p className={styles.note}>
          {t(
            '{names} still has unsaved changes. The saved version is pasted; the unsaved changes stay in the other workspace.',
            { names: quoted(unsaved) },
          )}
        </p>
      )}
      <Environments needs={needs} chosen={chosen} onChange={setChosen} />
    </Dialog>
  );
}
