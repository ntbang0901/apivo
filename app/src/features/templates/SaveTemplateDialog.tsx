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
      title={t('Lưu collection làm mẫu')}
      description={t(
        'Mẫu nằm trên máy này và dùng được trong mọi workspace. Giá trị bí mật không được lưu theo.',
      )}
      submitLabel={t('Lưu mẫu')}
      submitDisabled={!name.trim()}
      onClose={() => close()}
      onSubmit={() => close({ name: name.trim(), about: about.trim() })}
    >
      <TextField label={t('Tên mẫu')} value={name} onChange={setName} selectOnFocus />
      <TextField
        label={t('Mẫu này dùng để làm gì')}
        value={about}
        onChange={setAbout}
        placeholder={t('Không bắt buộc')}
      />
    </Dialog>
  );
}
