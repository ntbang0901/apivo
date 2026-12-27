import clsx from 'clsx';
import { Lock } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import { shownValue } from '@/editor/template';
import { likeBefore } from '@/editor/ValueForm';
import type { VisibleVariable } from '@/engine/api';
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

/** Chưa dùng được: chưa khai báo, chưa có giá trị, hoặc mục trong két chưa lấy được. */
export const isLacking = (variable: VisibleVariable | undefined): boolean =>
  !variable || variable.empty;

export function VariableRow({ name, variable, used = false, onCard }: Props) {
  const [editing, setEditing] = useState(false);
  const row = useRef<HTMLButtonElement>(null);
  const items = useVaultItems();
  const inVault = vaultItemOf(name) ?? variable?.fromVault ?? null;
  const trouble = inVault === null ? null : vaultTrouble(inVault, items);
  const isMissing = trouble !== null || isLacking(variable);
  const hidden = variable?.shadowed;
  const done = () => {
    setEditing(false);
    requestAnimationFrame(() => row.current?.focus());
  };
  if (editing && editable(variable)) {
    return (
      <div className={clsx(styles.row, styles.editing)}>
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

interface InputProps {
  variable: VisibleVariable;
  /** Xong bằng phím, con trỏ về lại dòng. */
  onDone: () => void;
  /** Người dùng đã đi chỗ khác. */
  onLeave: () => void;
}

/** Sửa ngay trên dòng: Enter hay rời ô là đặt giá trị của máy này, Esc là bỏ. */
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
    event.preventDefault();
    event.stopPropagation();
    settle(event.key === 'Enter', onDone);
  };
  return (
    <input
      // biome-ignore lint/a11y/noAutofocus: ô vừa hiện ra theo cú bấm của người dùng
      autoFocus
      className={styles.input}
      type={secret ? 'password' : 'text'}
      aria-label={t('Giá trị của {name}', { name })}
      value={text}
      placeholder={secret && !variable.empty ? '••••••' : t('Nhập giá trị')}
      autoComplete="off"
      spellCheck={false}
      onFocus={(event) => event.target.select()}
      onChange={(event) => setText(event.target.value)}
      onKeyDown={onKeyDown}
      onBlur={() => settle(true, onLeave)}
    />
  );
}
