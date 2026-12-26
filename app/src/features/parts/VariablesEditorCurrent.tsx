import { useEffect, useRef, useState } from 'react';
import { likeBefore } from '@/editor/ValueForm';
import { VariableField } from '@/editor/VariableField';
import type { LocalValue, VariableDoc, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { valueText } from '@/state/localValues';
import { Tooltip } from '@/ui/Tooltip';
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
  const [draft, setDraft] = useState<string | null>(null);
  const has = local !== undefined && !local.removed;
  const saved = has ? valueText(local.value) : '';

  const commit = () => {
    const text = draft;
    if (text === null || !row.name) return;
    // Ô chưa có giá trị riêng mà gõ rồi xóa hết thì người dùng chưa đặt gì cả.
    if (text === saved && (has || text === '')) {
      setDraft(null);
      return;
    }
    const value = likeBefore(text, local?.value ?? row.value);
    void attempt(t('Chưa cất được giá trị'), async () => {
      await call('variables.set', { scope, name: row.name, value, secret: false });
      setDraft((now) => (now === text ? null : now));
    });
  };
  // Ô có thể biến mất mà không mất focus trước, ví dụ khi đóng tab bằng phím tắt.
  const last = useRef(commit);
  last.current = commit;
  useEffect(() => () => last.current(), []);

  const { persist: differs, reset: own } = changeable(rows, local ? [local] : []);
  const placeholder = () => {
    if (local?.removed) return t('Script đã xóa biến trên máy này');
    return has ? '' : valueText(row.value);
  };
  return (
    <div className={styles.current}>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: chỉ nghe focus rời ô nhập bên trong */}
      <div
        onBlur={({ currentTarget, relatedTarget }) => {
          if (!currentTarget.contains(relatedTarget)) commit();
        }}
      >
        <VariableField
          plain
          multiline
          label={t('Current, dòng {row}', { row: index + 1 })}
          value={draft ?? saved}
          onChange={setDraft}
          variables={variables}
          placeholder={placeholder()}
          readOnly={!row.name}
          dim={!row.enabled}
        />
      </div>
      {(differs.length > 0 || own.length > 0) && (
        <div className={styles.rowActions}>
          {differs.length > 0 && (
            <Tooltip content={t('Ghi giá trị Current vào Initial, tức vào file')}>
              <button type="button" onClick={() => void persist(scope, rows, differs)}>
                Persist
              </button>
            </Tooltip>
          )}
          {own.length > 0 && (
            <Tooltip content={t('Bỏ giá trị Current, dùng lại Initial')}>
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
