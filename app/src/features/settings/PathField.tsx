import { t } from '@/i18n';
import { type FileTypes, platform } from '@/platform';
import { Button } from '@/ui/Button';
import { TextField } from '@/ui/TextField';

interface Props {
  label: string;
  value: string;
  onChange: (path: string) => void;
  types?: FileTypes[];
  placeholder?: string;
  hint?: string;
  /** Chooses where to write, instead of picking an existing file. */
  toSave?: string;
}

export function PathField({ label, value, onChange, types, placeholder, hint, toSave }: Props) {
  const pick = async () => {
    const path = toSave
      ? await platform.pickSavePath({ title: label, name: toSave })
      : (await platform.pickFiles({ title: label, ...(types ? { types } : {}) }))[0];
    if (path) onChange(path);
  };
  return (
    <TextField
      label={label}
      mono
      value={value}
      placeholder={placeholder}
      hint={hint}
      onChange={onChange}
      action={<Button onClick={() => void pick()}>{t('Choose…')}</Button>}
    />
  );
}
