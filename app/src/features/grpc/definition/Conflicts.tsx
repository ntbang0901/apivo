import { useState } from 'react';
import { CompareView } from '@/editor/CompareView';
import type { GrpcConflict } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { Select } from '@/ui/Select';
import styles from './Definition.module.css';

interface Props {
  conflicts: GrpcConflict[];
  close: (agreed?: boolean) => void;
}

/** A workspace file differs from the one just chosen: show the difference before overwriting. */
export function Conflicts({ conflicts, close }: Props) {
  const [path, setPath] = useState(conflicts[0]?.path ?? '');
  const shown = conflicts.find((one) => one.path === path) ?? conflicts[0];
  return (
    <Dialog
      title={t('Overwrite {count} {count:file|files} in the workspace?', {
        count: conflicts.length,
      })}
      description={t(
        'These files already exist in the workspace and differ from the ones you chose.',
      )}
      size="lg"
      submitLabel={t('Overwrite')}
      danger
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    >
      {conflicts.length > 1 && (
        <Select
          label={t('File')}
          value={path}
          options={conflicts.map((one) => ({ value: one.path, label: one.path }))}
          onChange={setPath}
        />
      )}
      {shown && (
        <div className={styles.compare}>
          <CompareView
            key={shown.path}
            left={{ title: t('Current: {path}', { path: shown.path }), text: shown.before }}
            right={{ title: t('Chosen'), text: shown.after }}
          />
        </div>
      )}
    </Dialog>
  );
}
