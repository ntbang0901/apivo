import { useState } from 'react';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';

/** Asks for a name nobody uses yet. */
export const askName = (title: string, initial: string, taken: string[]) =>
  openDialog<string>((close) => (
    <NameDialog title={title} initial={initial} taken={taken} close={close} />
  ));

interface Props {
  title: string;
  initial: string;
  taken: string[];
  close: (name?: string) => void;
}

function NameDialog({ title, initial, taken, close }: Props) {
  const [name, setName] = useState(initial);
  const wanted = name.trim();
  const clash = taken.some((other) => other.toLowerCase() === wanted.toLowerCase());
  return (
    <Dialog
      title={title}
      submitLabel={t('Save')}
      submitDisabled={!wanted || clash}
      onClose={() => close()}
      onSubmit={() => close(wanted)}
    >
      <TextField
        label={t('Name')}
        value={name}
        onChange={setName}
        selectOnFocus
        error={clash ? t('This name is taken') : null}
      />
    </Dialog>
  );
}
