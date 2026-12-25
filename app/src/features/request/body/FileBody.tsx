import { FolderOpen } from 'lucide-react';
import { VariableField } from '@/editor/VariableField';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import styles from './BodySection.module.css';
import { usePickFiles } from './pick';

interface Props {
  file: string;
  onChange: (file: string) => void;
  variables: VisibleVariable[];
}

export function FileBody({ file, onChange, variables }: Props) {
  const pick = usePickFiles();
  return (
    <div className={styles.file}>
      <div className={styles.pick}>
        <VariableField
          label={t('Đường dẫn file')}
          place="/body/file"
          value={file}
          onChange={onChange}
          variables={variables}
          placeholder="data/body.bin"
        />
        <Button
          icon={FolderOpen}
          onClick={async () => {
            const [chosen] = await pick(false);
            if (chosen) onChange(chosen);
          }}
        >
          {t('Chọn file…')}
        </Button>
      </div>
      <p className={styles.hint}>
        {t('Nội dung file được gửi nguyên vẹn. Đường dẫn tương đối tính từ thư mục workspace.')}
      </p>
    </div>
  );
}
