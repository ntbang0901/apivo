import type { BodyKind } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { moveInRadios } from '@/ui/radios';
import { Select } from '@/ui/Select';
import { bodyKinds, isText } from '../../parts/body/kinds';
import styles from './KindRadios.module.css';

type Choice = 'none' | 'multipart' | 'form' | 'raw' | 'file' | 'graphql';

const CHOICES: [Choice, string][] = [
  ['none', 'none'],
  ['multipart', 'form-data'],
  ['form', 'x-www-form-urlencoded'],
  ['raw', 'raw'],
  ['file', 'binary'],
  ['graphql', 'GraphQL'],
];

type Language = 'json' | 'xml' | 'text' | 'html' | 'javascript';

interface Props {
  kind: BodyKind;
  onChange: (kind: BodyKind) => void;
}

/** Body types as a row of radio buttons; raw adds a language box remembering the last choice. */
export function KindRadios({ kind, onChange }: Props) {
  const [last, setLast] = useMemory<Language>('raw language', 'json', 'app');
  const current: Choice = isText(kind) ? 'raw' : kind;
  const pick = (choice: Choice) => {
    if (choice === current) return;
    // Also remembers the language read from a file, so leaving and coming back does not turn it into JSON.
    if (isText(kind)) setLast(kind as Language);
    onChange(choice === 'raw' ? last : choice);
  };
  const languages = bodyKinds().filter((one): one is { value: Language; label: string } =>
    isText(one.value),
  );
  return (
    <>
      <div
        role="radiogroup"
        aria-label={t('Body type')}
        className={styles.radios}
        onKeyDown={moveInRadios}
      >
        {CHOICES.map(([value, label]) => (
          // biome-ignore lint/a11y/useSemanticElements: the dots are drawn by the theme, and arrows move as in a radio group
          <button
            key={value}
            type="button"
            role="radio"
            aria-checked={value === current}
            tabIndex={value === current ? 0 : -1}
            className={styles.radio}
            onClick={() => pick(value)}
          >
            <span className={styles.dot} />
            {label}
          </button>
        ))}
      </div>
      {/* In a narrow window the whole row collapses into a select. */}
      <Select
        size="sm"
        className={styles.narrow}
        label={t('Body type')}
        value={current}
        options={CHOICES.map(([value, label]) => ({ value, label }))}
        onChange={pick}
      />
      {current === 'raw' && (
        <Select
          plain
          size="sm"
          className={styles.language}
          label={t('Raw language')}
          value={kind as Language}
          options={languages}
          onChange={(next) => {
            setLast(next);
            onChange(next);
          }}
        />
      )}
    </>
  );
}
