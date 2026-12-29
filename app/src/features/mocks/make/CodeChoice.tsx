import type { MockMode } from '@/engine/api';
import { t } from '@/i18n';
import { Segmented, Switch } from '@/ui/Toggle';
import styles from '../NewMock.module.css';

export type Answers = 'examples' | MockMode;

/** The mock answers with saved examples, or with code generated from a source. */
export function CodeChoice({
  value,
  sync,
  canSync,
  onChange,
  onSync,
}: {
  value: Answers;
  sync: boolean;
  /** The source can still be read, to generate again. */
  canSync: boolean;
  onChange: (value: Answers) => void;
  onSync: (sync: boolean) => void;
}) {
  const hints: Record<Answers, string> = {
    examples: t('Returns the saved examples, adjusted on screen, nothing to write.'),
    static: t('Each endpoint gets JavaScript returning a fixed answer, for you to edit.'),
    stateful: t('Create, update and delete, remembered between calls, with input checks.'),
  };
  return (
    <>
      <div className={styles.field}>
        <span className={styles.label}>{t('Answers with')}</span>
        <Segmented
          label={t('Answers with')}
          value={value}
          options={[
            { value: 'examples', label: t('Saved examples') },
            { value: 'static', label: t('Simple code') },
            { value: 'stateful', label: t('Code with data') },
          ]}
          onChange={onChange}
        />
      </div>
      <p className={styles.hint}>{hints[value]}</p>
      {value !== 'examples' && canSync && (
        <Switch
          label={t('Update automatically when the source changes')}
          hint={t("Only while you haven't edited the code. After that the app asks first.")}
          checked={sync}
          onChange={onSync}
        />
      )}
    </>
  );
}
