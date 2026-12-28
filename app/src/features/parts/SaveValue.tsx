import { useState } from 'react';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { declareVariable } from '@/state/keepVariable';
import { GLOBALS, nameOf, nodeOf, pathTo, useTree } from '@/state/tree';
import { activeEnvironment, useVariables } from '@/state/variables';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { Checkbox, Switch } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import styles from './SaveValue.module.css';
import { looksSecret, soundsSecret } from './secrets';
import { nameProblem } from './variableName';

interface Props {
  /** Request có response này, hoặc phần tử đang sửa. `null` khi chữ không thuộc phần tử nào. */
  id: string | null;
  name: string;
  /** Thiếu thì hộp thoại có ô để gõ giá trị. */
  value?: string;
  /** Bật sẵn "Là bí mật". */
  secret?: boolean;
  /** Số chỗ khác có đúng giá trị này, để mời thay luôn. */
  others?: number;
}

export interface SavedValue {
  name: string;
  /** Thay cả những chỗ giống hệt khác. */
  all: boolean;
}

/** Hỏi tên và nơi cất rồi lưu một giá trị vào biến. `undefined` khi người dùng đổi ý. */
export const saveToVariable = (props: Props): Promise<SavedValue | undefined> =>
  openDialog<SavedValue>((close) => <SaveValue {...props} close={close} />);

const PREVIEW = 300;

/** Ngắn hơn thì thường chỉ tình cờ giống nhau, như số `1` trong địa chỉ và số `1` của một param. */
const TELLING = 4;

function SaveValue({
  id,
  name: initial,
  value: given,
  secret: preset = false,
  others = 0,
  close,
}: Props & { close: (saved?: SavedValue) => void }) {
  const place = id === null ? null : nodeOf(id) ? id : (docOf(id)?.parent ?? null);
  const [collection] = place ? pathTo(place) : [];
  const environments = useTree((state) => state.environments).filter((one) => one !== GLOBALS);
  const scopes = [
    ...environments.toSorted((a) => (a === activeEnvironment() ? -1 : 0)),
    ...(collection?.kind === 'collection' ? [collection.id] : []),
    GLOBALS,
  ];
  const [name, setName] = useState(initial.replace(/[{}|\s]+/g, '_'));
  const [scope, setScope] = useState(scopes[0] ?? GLOBALS);
  const [typed, setTyped] = useState('');
  const value = given ?? typed;
  const [chosen, setChosen] = useState<boolean | null>(preset || null);
  const [all, setAll] = useState((given?.length ?? 0) >= TELLING);
  const [busy, setBusy] = useState(false);
  const known = useVariables(place, environments.includes(scope) ? scope : null).find(
    (variable) => variable.scope === scope && variable.name === name.trim(),
  );
  // Biến đang là bí mật thì không được lặng lẽ biến nó thành chữ ai cũng đọc được.
  const isKept = known?.secret ?? false;
  const secret = isKept || (chosen ?? (soundsSecret(name) || looksSecret(value)));
  const problem = nameProblem(name);
  const save = async () => {
    setBusy(true);
    try {
      await declareVariable({ scope, name: name.trim(), value, secret });
      close({ name: name.trim(), all: all && others > 0 });
      toast(t('Saved to {{{name}}}', { name: name.trim() }), {
        kind: 'ok',
        description: scopeName(scope),
      });
    } catch (error) {
      setBusy(false);
      toastError(t("Couldn't save to the variable"), error);
    }
  };
  return (
    <Dialog
      title={given === undefined ? t('Add variable') : t('Save to variable')}
      submitLabel={given === undefined ? t('Add') : t('Save')}
      submitDisabled={!name.trim() || problem !== null}
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void save()}
    >
      <div className={styles.form}>
        <TextField
          label={t('Variable name')}
          value={name}
          onChange={setName}
          error={problem}
          hint={known ? t('This variable exists; its value will be replaced') : null}
          mono
          selectOnFocus
        />
        <div className={styles.field}>
          <span>{t('Save in')}</span>
          <Select
            label={t('Save in')}
            value={scope}
            options={scopes.map((value) => ({ value, label: scopeName(value) }))}
            onChange={setScope}
          />
          <span>{t('The value stays on this machine and never goes into workspace files.')}</span>
        </div>
        {given === undefined ? (
          <TextField
            label={t('Value')}
            type={secret ? 'password' : 'text'}
            value={typed}
            onChange={setTyped}
            mono
          />
        ) : (
          <div className={styles.field}>
            <span>{t('Value')}</span>
            <code className={styles.preview}>
              {secret ? '••••••••' : value.slice(0, PREVIEW) + (value.length > PREVIEW ? '…' : '')}
            </code>
          </div>
        )}
        <Switch
          label={t('Secret')}
          hint={t("Kept in this machine's encrypted storage and masked on screen.")}
          checked={secret}
          disabled={isKept}
          onChange={setChosen}
        />
        {others > 0 && (
          <Checkbox
            label={t('Also replace {count} other identical {count:place|places} in this request', {
              count: others,
            })}
            checked={all}
            onChange={setAll}
          />
        )}
      </div>
    </Dialog>
  );
}

function scopeName(scope: string): string {
  const node = nodeOf(scope);
  return node ? nameOf(node) : t('Globals');
}
