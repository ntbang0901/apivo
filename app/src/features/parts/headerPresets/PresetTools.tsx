import { useEffect, useRef } from 'react';
import type { Field, HeaderPreset, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { toast } from '@/ui/toast';
import { insertPreset } from './insert';
import { openPresets } from './PresetDialog';
import styles from './presets.module.css';

interface Props {
  rows: Field[];
  onChange: (rows: Field[]) => void;
  variables: VisibleVariable[];
  /** Names as this table writes them, for example metadata only accepts lowercase. */
  nameAs?: (name: string) => string;
}

/** Inserts a header preset into the table, or saves the table as a preset. */
export function PresetTools({ rows, onChange, variables, nameAs }: Props) {
  // The notice stays after the user edits more, so undo has to work on the latest table.
  const latest = useRef(rows);
  latest.current = rows;
  const hide = useRef<() => void>(undefined);
  useEffect(() => () => hide.current?.(), []);

  const insert = ({ name, headers }: HeaderPreset) => {
    const {
      rows: next,
      added,
      changed,
      undo,
    } = insertPreset(
      latest.current,
      nameAs ? headers.map((row) => ({ ...row, name: nameAs(row.name) })) : headers,
    );
    if (!added.length && !changed.length) {
      toast(t('The table already has every header of “{name}”', { name }));
      return;
    }
    onChange(next);
    const said = [
      added.length > 0 && t('added {names}', { names: added.join(', ') }),
      changed.length > 0 && t('changed {names}', { names: changed.join(', ') }),
    ];
    hide.current = toast(t('Inserted preset “{name}”', { name }), {
      description: said.filter(Boolean).join('; '),
      kind: 'ok',
      action: {
        label: t('Undo'),
        run: () => {
          onChange(undo(latest.current));
          hide.current?.();
        },
      },
    });
  };
  const open = (start?: Field[]) =>
    void openPresets({
      rows,
      variables,
      onInsert: insert,
      start: start && { id: '', name: '', headers: start },
    });
  const written = rows.filter((row) => row.enabled && row.name.trim());
  return (
    <span className={styles.tools}>
      <Button size="sm" variant="ghost" onClick={() => open()}>
        {t('Insert preset…')}
      </Button>
      <Button size="sm" variant="ghost" disabled={!written.length} onClick={() => open(written)}>
        {t('Save as preset…')}
      </Button>
    </span>
  );
}
