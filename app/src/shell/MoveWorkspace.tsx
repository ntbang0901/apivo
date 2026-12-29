import { useState } from 'react';
import type { KnownWorkspace } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';

interface Props {
  known: Pick<KnownWorkspace, 'id' | 'name' | 'path'>;
  close: () => void;
}

/** Asks for a new place and moves the whole workspace folder there. */
export function MoveWorkspace({ known: { id, name, path }, close }: Props) {
  const [target, setTarget] = useState(path);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const change = (next: string) => {
    setTarget(next);
    setProblem(null);
  };
  const pick = async () => {
    const parent = await platform.pickFolder({ title: t('Move into which folder?') });
    if (parent) change(`${parent.replace(/[\\/]+$/, '')}/${lastPart(path)}`);
  };
  const submit = async () => {
    setBusy(true);
    try {
      const moved = await call('workspace.move', { id, path: target.trim() });
      close();
      toast(t('Moved {name}', { name }), { kind: 'ok', description: moved });
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Move {name} to another folder', { name })}
      description={t(
        'The whole folder and every file in it is moved. Drafts, history and secret values stay with the workspace.',
      )}
      size="md"
      submitLabel={t('Move')}
      submitDisabled={!target.trim() || target.trim() === path}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <TextField
        label={t('New location')}
        value={target}
        onChange={change}
        mono
        error={problem}
        hint={t('This folder must be empty or not exist yet.')}
        action={<Button onClick={() => void pick()}>{t('Choose…')}</Button>}
      />
    </Dialog>
  );
}
