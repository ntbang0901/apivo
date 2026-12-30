import { useState } from 'react';
import { errorMessage } from '@/engine/client';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { guarded } from './confirm';
import styles from './server.module.css';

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
  children: React.ReactNode;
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
      submitDisabled={!ready}
      onClose={() => {
        if (!busy) close();
      }}
      onSubmit={() => void submit()}
    >
      <div className={styles.form}>
        {children}
        {failure && <Banner kind="error">{failure}</Banner>}
      </div>
    </Dialog>
  );
}
