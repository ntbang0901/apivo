import type { KeyboardEvent } from 'react';
import { Table } from '@/editor/Table';
import type { DotenvChoice } from '@/engine/api';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './DotenvFields.module.css';
import { EnvRows } from './EnvRows';

interface Props {
  choice: DotenvChoice;
  /** Missing for drag and drop or paste, because then the app does not know where the file is. */
  path: string | null;
  onChange: (choice: DotenvChoice) => void;
}

/** The values of the `.env` file, editable before importing. */
export function DotenvFields({ choice, path, onChange }: Props) {
  const { environments, nodes } = useTree();
  const { name, into, variables, watch } = choice;
  const target = (id: string | null) => {
    const { into: _, ...rest } = choice;
    onChange(id ? { ...rest, into: id } : rest);
  };
  // Enter in the table finishes one cell; it does not press Import.
  const holdEnter = (event: KeyboardEvent) => {
    if (event.key === 'Enter' && event.target instanceof HTMLInputElement) event.preventDefault();
  };
  return (
    <div className={styles.fields}>
      <div className={styles.target}>
        <Field id="import-into" label={t('Put into environment')}>
          <Select<string | null>
            id="import-into"
            label={t('Put into environment')}
            value={into ?? null}
            options={[
              { value: null, label: t('New environment') },
              ...environments.map((id) => ({ value: id, label: nodes[id]?.name ?? id })),
            ]}
            onChange={target}
          />
        </Field>
        {!into && (
          <TextField
            label={t('New environment name')}
            value={name}
            onChange={(next) => onChange({ ...choice, name: next })}
          />
        )}
      </div>
      <p className={styles.promise}>
        {t(
          'Values are kept on this machine only. Workspace files hold the variable names, not the values.',
        )}
      </p>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only stops Enter of the inner inputs */}
      <div onKeyDown={holdEnter}>
        <Table label={t('Variables in the file')} columns={[t('Name'), t('Value'), t('Secret')]}>
          <EnvRows
            variables={variables}
            onChange={(next) => onChange({ ...choice, variables: next })}
          />
        </Table>
      </div>
      {path ? (
        <Checkbox
          label={t('Watch this file and tell me when it changes')}
          checked={watch}
          onChange={(next) => onChange({ ...choice, watch: next })}
        />
      ) : (
        <p className={styles.hint}>
          {t(
            'To get notified when the file changes, import it with Choose files. Dropped or pasted content has no file path.',
          )}
        </p>
      )}
    </div>
  );
}
