import clsx from 'clsx';
import { Lock } from 'lucide-react';
import { type ChangeEvent, type FocusEvent, type KeyboardEvent, useRef, useState } from 'react';
import { shownValue } from '@/editor/template';
import { likeBefore } from '@/editor/ValueForm';
import type { VaultItemView, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { setTrial, TRIAL } from '@/state/trials';
import { originOf } from '@/state/variables';
import { useVaultItems, VAULT, vaultItemOf, vaultTrouble } from '@/state/vault';
import { toastError } from '@/ui/toast';
import styles from './VariablesPanel.module.css';

interface Props {
  name: string;
  variable: VisibleVariable | undefined;
  /** Dòng ở nhóm đầu: thiếu giá trị thì ô được viền để điền ngay, và ghi nơi giữ biến. */
  used?: boolean;
  /** Mở thẻ của biến, cho những thứ không sửa được ngay trên dòng. */
  onCard: (element: HTMLElement) => void;
}

/** Giá trị nào gõ thẳng trên dòng được. Biến chưa khai báo, két và dataset cần chọn thêm trong thẻ. */
function editable(variable: VisibleVariable | undefined): variable is VisibleVariable {
  if (!variable || variable.origin === 'dataset') return false;
  return variable.scope !== VAULT && !variable.fromVault && vaultItemOf(variable.name) === null;
}

/** Mục trong két mà biến này lấy giá trị đang vướng gì, `null` khi không vướng hay không lấy từ két. */
function troubleOf(name: string, variable: VisibleVariable | undefined, items: VaultItemView[]) {
  const inVault = vaultItemOf(name) ?? variable?.fromVault ?? null;
  return inVault === null ? null : vaultTrouble(inVault, items);
}

/** Chưa dùng được: chưa khai báo, chưa có giá trị, hoặc mục trong két chưa lấy được. */
export const isLacking = (
  name: string,
  variable: VisibleVariable | undefined,
  items: VaultItemView[],
): boolean => !variable || variable.empty || troubleOf(name, variable, items) !== null;

export function VariableRow({ name, variable, used = false, onCard }: Props) {
  const [editing, setEditing] = useState(false);
  const row = useRef<HTMLButtonElement>(null);
  const items = useVaultItems();
  const trouble = troubleOf(name, variable, items);
  const isMissing = isLacking(name, variable, items);
  const hidden = variable?.shadowed;
  const done = () => {
    setEditing(false);
    requestAnimationFrame(() => row.current?.focus());
  };
  if (editing && editable(variable)) {
    return (
      <div className={styles.row}>
        <span className={styles.name}>{name}</span>
        <ValueInput variable={variable} onDone={done} onLeave={() => setEditing(false)} />
      </div>
    );
  }
  return (
    <button
      ref={row}
      type="button"
      className={clsx(styles.row, hidden && styles.hidden)}
      data-lacking={(used && isMissing) || undefined}
      title={hidden ? t('Có biến cùng tên ở nơi được ưu tiên hơn') : undefined}
      onClick={(event) => (editable(variable) ? setEditing(true) : onCard(event.currentTarget))}
      onContextMenu={(event) => {
        event.preventDefault();
        onCard(event.currentTarget);
      }}
    >
      <span className={styles.name}>{name}</span>
      <span className={styles.cell}>
        <span className={styles.value}>
          <Value variable={variable} trouble={trouble} />
        </span>
        {used && variable && <span className={styles.origin}>{originOf(variable)}</span>}
        {!used && isMissing && (
          <span role="img" aria-label={t('chưa có giá trị')} className={styles.lack} />
        )}
      </span>
    </button>
  );
}

function Value({
  variable,
  trouble,
}: {
  variable: VisibleVariable | undefined;
  trouble: string | null;
}) {
  if (trouble) return <span className={styles.missing}>{trouble}</span>;
  if (!variable) return <em>{t('Chưa có biến này')}</em>;
  if (variable.empty) {
    return <em>{variable.secret ? t('Chưa có trên máy này') : t('Nhập giá trị')}</em>;
  }
  return (
    <>
      {variable.secret && <Lock size={11} aria-label={t('Bí mật')} />}
      {shownValue(variable)}
    </>
  );
}

type Field = HTMLInputElement | HTMLTextAreaElement;

const MOST_ROWS = 6;
const rowsOf = (text: string) => Math.min(MOST_ROWS, text.split('\n').length);

interface InputProps {
  variable: VisibleVariable;
  /** Xong bằng phím, con trỏ về lại dòng. */
  onDone: () => void;
  /** Người dùng đã đi chỗ khác. */
  onLeave: () => void;
}

/** Sửa ngay trên dòng: Enter hay rời ô là đặt giá trị của máy này, ⇧Enter xuống dòng, Esc là bỏ. */
function ValueInput({ variable, onDone, onLeave }: InputProps) {
  const { scope, name, secret, value } = variable;
  const before = secret ? '' : shownValue(variable);
  const [text, setText] = useState(before);
  const isSettled = useRef(false);
  const settle = (keep: boolean, then: () => void) => {
    if (isSettled.current) return;
    isSettled.current = true;
    if (keep && text !== before) void save();
    then();
  };
  const save = async () => {
    if (scope === TRIAL) return setTrial(name, text);
    try {
      await call('variables.set', { scope, name, value: likeBefore(text, value), secret });
    } catch (error) {
      toastError(t('Chưa đặt được giá trị'), error);
    }
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key !== 'Enter' && event.key !== 'Escape') return;
    if (event.key === 'Enter' && (event.shiftKey || event.altKey)) return;
    event.preventDefault();
    event.stopPropagation();
    settle(event.key === 'Enter', onDone);
  };
  const field = {
    className: styles.input,
    'aria-label': t('Giá trị của {name}', { name }),
    value: text,
    placeholder: secret && !variable.empty ? '••••••' : t('Nhập giá trị'),
    autoComplete: 'off',
    spellCheck: false,
    onFocus: ({ target }: FocusEvent<Field>) => target.select(),
    onChange: ({ target }: ChangeEvent<Field>) => setText(target.value),
    onKeyDown,
    onBlur: () => settle(true, onLeave),
  };
  // Ô một dòng tự bỏ mọi dấu xuống dòng, nên giá trị nhiều dòng mà sửa trong đó là hỏng.
  // biome-ignore lint/a11y/noAutofocus: ô vừa hiện ra theo cú bấm của người dùng
  if (!secret) return <textarea autoFocus rows={rowsOf(text)} {...field} />;
  // biome-ignore lint/a11y/noAutofocus: như trên
  return <input autoFocus type="password" {...field} />;
}
