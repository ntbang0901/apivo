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
      title={given === undefined ? t('Thêm biến') : t('Lưu vào biến')}
      submitLabel={given === undefined ? t('Thêm') : t('Lưu')}
      submitDisabled={!name.trim() || problem !== null}
      busy={busy}
      onClose={() => close()}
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
        {given === undefined ? (
          <TextField
            label={t('Giá trị')}
            type={secret ? 'password' : 'text'}
            value={typed}
            onChange={setTyped}
            mono
          />
        ) : (
          <div className={styles.field}>
            <span>{t('Giá trị')}</span>
            <code className={styles.preview}>
              {secret ? '••••••••' : value.slice(0, PREVIEW) + (value.length > PREVIEW ? '…' : '')}
            </code>
          </div>
        )}
        <Switch
          label={t('Là bí mật')}
          hint={
            secret
              ? t('Cất trong kho mã hóa của máy này và bị che trên màn hình.')
              : t('Giá trị chỉ lưu trên máy này, không vào file workspace.')
          }
          checked={secret}
          disabled={isKept}
          onChange={setChosen}
        />
        {others > 0 && (
          <Checkbox
            label={t('Thay cả {count} chỗ giống hệt khác trong request này', { count: others })}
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
  return node ? nameOf(node) : t('Biến toàn cục');
}
