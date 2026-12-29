import type { ImportError } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { Banner } from '@/ui/Notice';
import styles from './Problem.module.css';

/** Why it could not be read, and at which line. */
export function Problem({ problem }: { problem: ImportError }) {
  const { message, line, column } = problem;
  return (
    <div className={styles.problem}>
      <Banner kind="error">
        {sentence(message)}
        {line !== null && (
          <div className={styles.at}>
            {column === null
              ? t('On line {line}', { line })
              : t('On line {line}, column {column}', { line, column })}
          </div>
        )}
      </Banner>
    </div>
  );
}
