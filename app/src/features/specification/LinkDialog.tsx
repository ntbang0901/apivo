import { useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import styles from './specification.module.css';

interface Props {
  collection: string;
  current: string;
  /** `true` once linked. */
  close: (linked?: boolean) => void;
}

export function LinkDialog({ collection, current, close }: Props) {
  const [source, setSource] = useState(current);
  const [problem, setProblem] = useState<string | null>(null);
  const [isBusy, setBusy] = useState(false);
  const pick = async () => {
    const [path] = await platform.pickFiles({
      title: t('Choose the specification'),
      types: [{ name: 'OpenAPI, Swagger', extensions: ['yaml', 'yml', 'json'] }],
    });
    if (path) setSource(path);
  };
  const link = async () => {
    setBusy(true);
    setProblem(null);
    try {
      const done = await call('spec.link', { collection, source });
      // The comparison opens next, and says by itself that there is a link.
      if (done.stripped) {
        toast(t('Linked to the specification'), {
          kind: 'ok',
          description: t('The account or token in the address is not saved.'),
        });
      }
      close(true);
    } catch (error) {
      setProblem(sentence(errorMessage(error)));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Link to specification')}
      onClose={() => close()}
      onSubmit={() => void link()}
      submitLabel={t('Link')}
      submitDisabled={!source.trim()}
      busy={isBusy}
    >
      <TextField
        label={t('File or URL')}
        value={source}
        onChange={setSource}
        mono
        error={problem}
        hint={t(
          'A file in the workspace or on this computer, or an http(s) address of an OpenAPI or Swagger document.',
        )}
        action={
          <Button className={styles.choose} onClick={() => void pick()}>
            {t('Choose file…')}
          </Button>
        }
      />
    </Dialog>
  );
}
