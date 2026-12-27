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

/** File trong workspace khác với file vừa chọn: cho xem chỗ khác rồi mới ghi đè. */
export function Conflicts({ conflicts, close }: Props) {
  const [path, setPath] = useState(conflicts[0]?.path ?? '');
  const shown = conflicts.find((one) => one.path === path) ?? conflicts[0];
  return (
    <Dialog
      title={t('Ghi đè {count} file trong workspace?', { count: conflicts.length })}
      description={t('Những file này đã có trong workspace và nội dung khác với file vừa chọn.')}
      size="lg"
      submitLabel={t('Ghi đè')}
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
            left={{ title: t('Đang có: {path}', { path: shown.path }), text: shown.before }}
            right={{ title: t('Vừa chọn'), text: shown.after }}
          />
        </div>
      )}
    </Dialog>
  );
}
