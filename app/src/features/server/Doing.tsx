import { type ReactNode, useState } from 'react';
import { errorMessage } from '@/engine/client';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { guarded } from './confirm';
import { Outcome } from './Outcome';
import styles from './server.module.css';

/**
 * Opens a form, then what `show` opens with the result: in one step, as closing that has to lead the
 * keyboard back to where the form was opened from. Whether the form was filled in.
 */
export async function openThen<T>(
  form: (close: (result?: T) => void) => ReactNode,
  show: (result: T) => unknown,
): Promise<boolean> {
  const result = await openDialog<T>((close) =>
    form((made) => {
      if (made !== undefined) show(made);
      close(made);
    }),
  );
  return result !== undefined;
}

/**
 * A dialog that runs `work` on submit and stays open, saying why, when it fails. It does not close
 * while the server answers: a key or a code made meanwhile is shown only once, and would be lost.
 */
export function Doing<T>({
  server,
  work,
  close,
  ready = true,
  children,
  ...words
}: {
  server: string;
  title: string;
  description: string;
  submitLabel: string;
  danger?: boolean;
  ready?: boolean;
  /** Clicking outside does not close it. */
  steady?: boolean;
  work: () => Promise<T>;
  close: (result?: T) => void;
  children: ReactNode;
}) {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const submit = async () => {
    setBusy(true);
    setFailure(null);
    try {
      const done = await guarded(server, work);
      if (done) close(done.value);
      else setBusy(false);
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      {...words}
      size="md"
      busy={busy}
      waiting={busy}
      submitDisabled={!ready}
      onClose={() => {
        if (!busy) close();
      }}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
        {children}
        <Outcome failure={failure} />
      </div>
    </Dialog>
  );
}
