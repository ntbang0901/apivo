import { FolderOpen } from 'lucide-react';
import { VariableField } from '@/editor/VariableField';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import styles from './BodyContent.module.css';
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
          label={t('File path')}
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
          {t('Choose a file…')}
        </Button>
      </div>
      <p className={styles.hint}>
        {t('The file is sent as is. Relative paths start at the workspace folder.')}
      </p>
    </div>
  );
}
