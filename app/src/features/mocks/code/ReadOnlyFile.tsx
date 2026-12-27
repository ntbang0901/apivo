import clsx from 'clsx';
import { FolderOpen } from 'lucide-react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { MockFile } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import styles from './Code.module.css';

/** Dữ liệu và code dùng chung giữa các mock thì sửa bằng editor ngoài. */
export function ReadOnlyFile({ file }: { file: MockFile }) {
  return (
    <div className={styles.main}>
      <div className={styles.bar}>
        <code className={clsx(styles.name, 'selectable')}>{file.name}</code>
        <span className={styles.size}>{formatBytes(file.size)}</span>
        <Button size="sm" icon={FolderOpen} onClick={() => void platform.reveal(file.path)}>
          {t('Mở thư mục chứa file')}
        </Button>
      </div>
      <p className={styles.hint}>
        {t('App chỉ cho xem file này. Sửa bằng editor của bạn, mock đọc lại ngay.')}
      </p>
      {file.text === null ? (
        <p className={styles.hint}>{t('File này không phải chữ.')}</p>
      ) : (
        <CodeEditor
          key={file.name}
          label={t('Nội dung của {file}', { file: file.name })}
          value={file.text}
          language={file.name.endsWith('.js') ? 'javascript' : 'text'}
          className={styles.editor}
        />
      )}
    </div>
  );
}
