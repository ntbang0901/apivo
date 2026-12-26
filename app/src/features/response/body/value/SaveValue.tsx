import { useState } from 'react';
import { t } from '@/i18n';
import { docOf, keepValue } from '@/state/docs';
import { requestOf } from '@/state/send';
import { GLOBALS, nameOf, nodeOf, pathTo, useTree } from '@/state/tree';
import { activeEnvironment, useVariables } from '@/state/variables';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import { soundsSecret } from './path';
import styles from './value.module.css';

interface Props {
  /** Tên của response đang xem, xem `requestOf`. */
  id: string;
  name: string;
  value: string;
}

/** Hỏi tên và nơi cất rồi lưu một giá trị trong response vào biến. */
export async function saveToVariable(props: Props): Promise<void> {
  await openDialog((close) => <SaveValue {...props} onClose={() => close()} />);
}

const PREVIEW = 300;

function SaveValue({ id: key, name: initial, value, onClose }: Props & { onClose: () => void }) {
  const id = requestOf(key);
  const place = nodeOf(id) ? id : (docOf(id)?.parent ?? null);
  const collection = place ? pathTo(place)[0] : undefined;
  const environments = useTree((state) => state.environments).filter((one) => one !== GLOBALS);
  const scopes = [
    ...environments.toSorted((a) => (a === activeEnvironment() ? -1 : 0)),
    ...(collection ? [collection.id] : []),
    GLOBALS,
  ];
  const [name, setName] = useState(initial.replace(/[{}\s]+/g, '_'));
  const [scope, setScope] = useState(scopes[0] ?? GLOBALS);
  const [chosen, setChosen] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const known = useVariables(place, environments.includes(scope) ? scope : null).find(
    (variable) => variable.scope === scope && variable.name === name.trim(),
  );
  // Biến đang là bí mật thì không được lặng lẽ biến nó thành chữ ai cũng đọc được.
  const isKept = known?.secret ?? false;
  const secret = isKept || (chosen ?? soundsSecret(name));
  const problem = /[{}\s]/.test(name.trim())
    ? t('Tên không được có dấu cách hay dấu ngoặc nhọn')
    : null;
  const save = async () => {
    setBusy(true);
    try {
      await keepValue({ scope, name: name.trim(), value, secret });
      onClose();
      toast(t('Đã lưu vào {{{name}}}', { name: name.trim() }), {
        kind: 'ok',
        description: scopeName(scope),
      });
    } catch (error) {
      setBusy(false);
      toastError(t('Chưa lưu được vào biến'), error);
    }
  };
  return (
    <Dialog
      title={t('Lưu vào biến')}
      submitLabel={t('Lưu')}
      submitDisabled={!name.trim() || problem !== null}
      busy={busy}
      onClose={onClose}
      onSubmit={() => void save()}
    >
      <div className={styles.form}>
        <TextField
          label={t('Tên biến')}
          value={name}
          onChange={setName}
          error={problem}
          hint={known ? t('Biến này đã có, giá trị cũ sẽ được thay') : null}
          mono
          selectOnFocus
        />
        <div className={styles.field}>
          <span>{t('Lưu ở')}</span>
          <Select
            label={t('Lưu ở')}
            value={scope}
            options={scopes.map((value) => ({ value, label: scopeName(value) }))}
            onChange={setScope}
          />
        </div>
        <div className={styles.field}>
          <span>{t('Giá trị')}</span>
          <code className={styles.preview}>
            {secret ? '••••••••' : value.slice(0, PREVIEW) + (value.length > PREVIEW ? '…' : '')}
          </code>
        </div>
        <Switch
          label={t('Là bí mật')}
          hint={t('Cất trong kho mã hóa của máy này và bị che trên màn hình.')}
          checked={secret}
          disabled={isKept}
          onChange={setChosen}
        />
      </div>
    </Dialog>
  );
}

function scopeName(scope: string): string {
  const node = nodeOf(scope);
  return node ? nameOf(node) : t('Biến toàn cục');
}
