import clsx from 'clsx';
import { Eye, EyeOff, Lock } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import { shownValue } from '@/editor/template';
import { likeBefore } from '@/editor/ValueForm';
import type { VaultItemView, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { setTrial, TRIAL } from '@/state/trials';
import { originOf } from '@/state/variables';
import { useVaultItems, VAULT, vaultItemOf, vaultTrouble } from '@/state/vault';
import { IconButton } from '@/ui/Button';
import { toastError } from '@/ui/toast';
import { ValueBox } from '@/ui/ValueBox';
import styles from './VariablesPanel.module.css';

interface Props {
  name: string;
  variable: VisibleVariable | undefined;
  /**
   * A row of the first group: with a missing value the field is outlined to fill in at once, and the holder
   * of the variable is noted.
   */
  used?: boolean;
  /** Opens the variable card, for what cannot be edited on the row. */
  onCard: (element: HTMLElement) => void;
}

/**
 * Which values can be typed right on the row. Undeclared variables, the vault and datasets need more choices
 * on the card.
 */
function editable(variable: VisibleVariable | undefined): variable is VisibleVariable {
  if (!variable || variable.origin === 'dataset') return false;
  return variable.scope !== VAULT && !variable.fromVault && vaultItemOf(variable.name) === null;
}

/** What is wrong with the vault item this variable reads, `null` when nothing or not from the vault. */
function troubleOf(name: string, variable: VisibleVariable | undefined, items: VaultItemView[]) {
  const inVault = vaultItemOf(name) ?? variable?.fromVault ?? null;
  return inVault === null ? null : vaultTrouble(inVault, items);
}

/** Not usable yet: undeclared, without a value, or the vault item cannot be fetched. */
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
      title={hidden ? t('A variable with the same name takes priority') : undefined}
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
          <span role="img" aria-label={t('needs a value')} className={styles.lack} />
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
  if (!variable) return <em>{t('No such variable yet')}</em>;
  if (variable.empty) {
    return <em>{variable.secret ? t('Not on this machine yet') : t('Enter value')}</em>;
  }
  return (
    <>
      {variable.secret && <Lock size={11} aria-label={t('Secret')} />}
      {shownValue(variable)}
    </>
  );
}

interface InputProps {
  variable: VisibleVariable;
  /** Finished by keyboard, so focus returns to the row. */
  onDone: () => void;
  /** The user has gone elsewhere. */
  onLeave: () => void;
}

/**
 * Editing on the row: Enter or leaving the field sets this machine's value, Shift+Enter breaks the line, Esc
 * discards.
 */
function ValueInput({ variable, onDone, onLeave }: InputProps) {
  const { scope, name, secret, value } = variable;
  const initial = secret ? '' : shownValue(variable);
  const [text, setText] = useState(initial);
  /** The text already in the box, so a value the user only looked at is not stored again. */
  const [before, setBefore] = useState(initial);
  const [seen, setSeen] = useState(!secret);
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
      toastError(t("Couldn't set the value"), error);
    }
  };
  const reveal = async () => {
    // Once read or typed, only lift the mask: reading again would lose the text being edited.
    if (text !== initial) return setSeen(true);
    try {
      const kept = (await call('variables.reveal', { scope, name })) ?? '';
      setText(kept);
      setBefore(kept);
      setSeen(true);
    } catch (error) {
      toastError(t("Couldn't read the value"), error);
    }
  };
  const hide = () => {
    setSeen(false);
    // A masked multiline box is still read out by screen readers, so drop a value that was only
    // looked at. Typed text has to stay.
    if (text !== before) return;
    setText(initial);
    setBefore(initial);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    settle(false, onDone);
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only listens to the field and button inside
    <span
      className={styles.editing}
      onKeyDown={onKeyDown}
      onBlur={({ currentTarget, relatedTarget }) => {
        if (!currentTarget.contains(relatedTarget)) settle(true, onLeave);
      }}
    >
      <ValueBox
        autoFocus
        className={styles.input}
        // An ordinary value, such as a long address, reads better when it wraps.
        wrap={secret ? 'off' : 'soft'}
        aria-label={t('Value of {name}', { name })}
        masked={!seen}
        value={text}
        placeholder={secret && !variable.empty ? '••••••' : t('Enter value')}
        onFocus={({ target }) => target.select()}
        onValue={setText}
        onEnter={() => settle(true, onDone)}
      />
      {secret && !variable.empty && (
        // The button stays put and takes no focus: if it were removed, or WebKit gave it no focus, the
        // field would think the user went elsewhere and close.
        <IconButton
          label={seen ? t('Hide value') : t('Show value')}
          icon={seen ? EyeOff : Eye}
          size="sm"
          onPointerDown={(event) => event.preventDefault()}
          onClick={() => (seen ? hide() : void reveal())}
        />
      )}
    </span>
  );
}
