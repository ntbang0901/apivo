import { useId, useRef } from 'react';
import { flash, useRevealWithin } from '@/editor/place';
import type { MockFaults } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { Field, NumberField } from '@/ui/TextField';
import styles from './Scenarios.module.css';

interface Props {
  /** This part's address inside the mock. */
  place: string;
  faults: MockFaults;
  onChange: (faults: MockFaults) => void;
}

type Numeric = 'delayMs' | 'delayMaxMs' | 'failFirst' | 'status' | 'perMinute' | 'chaosPercent';

/** The faults of one scenario. */
export function Faults({ place, faults, onChange }: Props) {
  const own = useId();
  const only = useRef<HTMLTextAreaElement>(null);
  useRevealWithin(`${place}/only`, (rest) => {
    const field = only.current;
    const line = Number.parseInt(rest, 10);
    if (!field) return;
    const from = faults.only.slice(0, line).reduce((sum, one) => sum + one.length + 1, 0);
    field.focus();
    field.setSelectionRange(from, from + (faults.only[line]?.length ?? 0));
    field.scrollIntoView({ block: 'nearest' });
    flash(field);
  });
  const number = (key: Numeric, label: string, hint: string, max: number, unit?: string) => (
    <NumberField
      label={label}
      hint={hint}
      value={faults[key] ?? null}
      placeholder={t('No')}
      // A code below 200 is not an error response.
      min={key === 'status' ? 200 : 0}
      max={max}
      {...(unit ? { unit } : {})}
      onChange={(value) => {
        const { [key]: _, ...others } = faults;
        onChange(value === null || value === 0 ? others : { ...others, [key]: value });
      }}
    />
  );
  return (
    <div className={styles.fields}>
      {number('delayMs', t('Wait before answering'), t('Simulate a slow server.'), 600_000, 'ms')}
      {number('delayMaxMs', t('Longest wait'), t('When set, the wait is random.'), 600_000, 'ms')}
      {number('status', t('Return an error status'), t('For example 500 or 503.'), 599)}
      {number(
        'failFirst',
        t('Fail only the first few calls'),
        t('After that, answer normally.'),
        1000,
      )}
      {number('perMinute', t('Limit per minute'), t('Calls above this get 429.'), 100_000)}
      {number(
        'chaosPercent',
        t('Random errors'),
        t('Percentage of calls that get a 5xx error.'),
        100,
        '%',
      )}
      <div className={styles.wide}>
        <Field id={own} label={t('Connection fault')}>
          <Select
            id={own}
            label={t('Connection fault')}
            value={faults.end ?? ''}
            options={[
              { value: '', label: t('None') },
              { value: 'close', label: t('Close immediately without a response') },
              { value: 'hang', label: t('Never respond, until the client times out') },
              { value: 'cut', label: t('Send half the response, then drop the connection') },
            ]}
            onChange={(end) => {
              const { end: _, ...others } = faults;
              onChange(end === '' ? others : { ...others, end });
            }}
          />
        </Field>
      </div>
      <label className={styles.wide}>
        <span className={styles.label}>{t('Only apply to these endpoints, one per line')}</span>
        <textarea
          ref={only}
          className={`${styles.area} mono`}
          rows={3}
          spellCheck={false}
          placeholder="POST /orders/*"
          value={faults.only.join('\n')}
          onChange={(event) =>
            onChange({ ...faults, only: event.target.value ? event.target.value.split('\n') : [] })
          }
        />
      </label>
    </div>
  );
}
