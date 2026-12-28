import { useState } from 'react';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { TextField } from '@/ui/TextField';

interface Props {
  initial: string;
  close: (words?: { name: string; about: string }) => void;
}

export function SaveTemplateDialog({ initial, close }: Props) {
  const [name, setName] = useState(initial);
  const [about, setAbout] = useState('');
  return (
    <Dialog
      title={t('Save the collection as a template')}
      description={t(
        "Templates stay on this machine and work in every workspace. Secret values aren't saved with them.",
      )}
      submitLabel={t('Save template')}
      submitDisabled={!name.trim()}
      onClose={() => close()}
      onSubmit={() => close({ name: name.trim(), about: about.trim() })}
    >
      <TextField label={t('Template name')} value={name} onChange={setName} selectOnFocus />
      <TextField
        label={t('What this template is for')}
        value={about}
        onChange={setAbout}
        placeholder={t('Optional')}
      />
    </Dialog>
  );
}
