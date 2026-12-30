import { likeBefore } from '@/editor/ValueForm';
import { VariableField } from '@/editor/VariableField';
import type { LocalValue, VariableDoc, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { valueText } from '@/state/localValues';
import { Tooltip } from '@/ui/Tooltip';
import { toastError } from '@/ui/toast';
import { useHeldText } from './heldText';
import styles from './VariablesEditor.module.css';
import { changeable, persist, reset } from './VariablesEditorPersist';

interface Props {
  scope: string;
  row: VariableDoc;
  rows: VariableDoc[];
  index: number;
  local: LocalValue | undefined;
  variables: VisibleVariable[];
}

/**
 * The Current field: a value only on this machine, stored on leaving the field. Unset, it shows Initial
 * faded, which is what is being sent.
 */
export function CurrentCell({ scope, row, rows, index, local, variables }: Props) {
  const has = local !== undefined && !local.removed;
  const saved = has ? valueText(local.value) : '';

  const save = async (text: string) => {
    if (!row.name) return;
    // Typing and then erasing in a field with no own value means the user set nothing.
    if (text === saved && (has || text === '')) {
      setDraft(null);
      return;
    }
    const value = likeBefore(text, local?.value ?? row.value);
    try {
      await call('variables.set', { scope, name: row.name, value, secret: false });
    } catch (error) {
      toastError(t("Couldn't store the value"), error);
      throw error;
    }
    setDraft((now) => (now === text ? null : now));
  };
  const { draft, setDraft, type, keep } = useHeldText(`current ${scope} ${row.name}`, save);

  const { persist: differs, reset: own } = changeable(rows, local ? [local] : []);
  const placeholder = () => {
    if (local?.removed) return t('A script unset this variable on this machine');
    return has ? '' : valueText(row.value);
  };
  return (
    <div className={styles.current}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only listens to the inner input */}
      <div
        onBlur={({ currentTarget, relatedTarget }) => {
          if (!currentTarget.contains(relatedTarget)) keep();
        }}
      >
        <VariableField
          plain
          multiline
          label={t('Current, row {row}', { row: index + 1 })}
          value={draft ?? saved}
          onChange={type}
          variables={variables}
          placeholder={placeholder()}
          readOnly={!row.name}
          dim={!row.enabled}
        />
      </div>
      {(differs.length > 0 || own.length > 0) && (
        <div className={styles.rowActions}>
          {differs.length > 0 && (
            <Tooltip content={t('Write the Current value into Initial, which is in the file')}>
              <button type="button" onClick={() => void persist(scope, rows, differs)}>
                Persist
              </button>
            </Tooltip>
          )}
          {own.length > 0 && (
            <Tooltip content={t('Drop the Current value and use Initial again')}>
              <button type="button" onClick={() => void reset(scope, own)}>
                Reset
              </button>
            </Tooltip>
          )}
        </div>
      )}
    </div>
  );
}
