import clsx from 'clsx';
import { FolderOpen } from 'lucide-react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { MockFile } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import styles from './Code.module.css';

/** Data and code shared between mocks are edited in an external editor. */
export function ReadOnlyFile({ file }: { file: MockFile }) {
  return (
    <div className={styles.main}>
      <div className={styles.bar}>
        <code className={clsx(styles.name, 'selectable')}>{file.name}</code>
        <span className={styles.size}>{formatBytes(file.size)}</span>
        <Button size="sm" icon={FolderOpen} onClick={() => void platform.reveal(file.path)}>
          {t('Open containing folder')}
        </Button>
      </div>
      <p className={styles.hint}>
        {t('The app only shows this file. Edit it in your editor and the mock reloads it.')}
      </p>
      {file.text === null ? (
        <p className={styles.hint}>{t("This file isn't text.")}</p>
      ) : (
        <CodeEditor
          key={file.name}
          label={t('Content of {file}', { file: file.name })}
          value={file.text}
          language={file.name.endsWith('.js') ? 'javascript' : 'text'}
          className={styles.editor}
        />
      )}
    </div>
  );
}
