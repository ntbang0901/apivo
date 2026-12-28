import { likeBefore } from '@/editor/ValueForm';
import { VariableField } from '@/editor/VariableField';
import type { LocalValue, VariableDoc, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { valueText } from '@/state/localValues';
import { Tooltip } from '@/ui/Tooltip';
import { useHeldText } from './heldText';
import { attempt } from './items';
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
 * Ô Current: giá trị chỉ nằm trên máy này, được cất khi rời ô. Chưa đặt thì hiện mờ Initial, là giá
 * trị đang được gửi đi.
 */
export function CurrentCell({ scope, row, rows, index, local, variables }: Props) {
  const has = local !== undefined && !local.removed;
  const saved = has ? valueText(local.value) : '';

  const save = async (text: string) => {
    if (!row.name) return;
    // Ô chưa có giá trị riêng mà gõ rồi xóa hết thì người dùng chưa đặt gì cả.
    if (text === saved && (has || text === '')) {
      setDraft(null);
      return;
    }
    const value = likeBefore(text, local?.value ?? row.value);
    await attempt(t("Couldn't store the value"), async () => {
      await call('variables.set', { scope, name: row.name, value, secret: false });
      setDraft((now) => (now === text ? null : now));
    });
  };
  const { draft, setDraft, type, keep } = useHeldText(`current ${scope} ${row.name}`, save);

  const { persist: differs, reset: own } = changeable(rows, local ? [local] : []);
  const placeholder = () => {
    if (local?.removed) return t('A script unset this variable on this machine');
    return has ? '' : valueText(row.value);
  };
  return (
    <div className={styles.current}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: chỉ nghe ô nhập bên trong */}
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
