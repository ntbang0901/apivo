import { useId, useState } from 'react';
import type { JsonValue, OptionSpec, SnippetTarget } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Switch } from '@/ui/Toggle';
import { OPTION_TEXTS } from './options';
import styles from './StylePanel.module.css';
import { useResolve, useStyles } from './state';

interface Props {
  /** The panel's `id`, for the button that opens it to point at. */
  id: string;
  target: SnippetTarget;
  secrets: boolean;
  /** `null` when code always writes values as in the request, with nothing to choose. */
  onSecrets: ((secrets: boolean) => void) | null;
  onClose: () => void;
}

/** The code style, opened above the code to see it change with each toggle. */
export function StylePanel({ id, target, secrets, onSecrets, onClose }: Props) {
  const [resolve, setResolve] = useResolve();
  const [all, setAll] = useStyles();
  const values = all[target.id] ?? {};
  const change = (option: string, value: JsonValue) => {
    const { [option]: _, ...rest } = values;
    const isDefault = target.options.some((spec) => spec.id === option && spec.default === value);
    setAll({ ...all, [target.id]: isDefault ? rest : { ...rest, [option]: value } });
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only catches Escape from the inner fields
    <div
      id={id}
      className={styles.panel}
      onKeyDown={(event) => {
        if (event.key !== 'Escape' || event.defaultPrevented) return;
        event.stopPropagation();
        onClose();
      }}
    >
      {onSecrets && (
        <>
          <Switch
            label={t('Replace variables with values')}
            hint={t('When off, every {{variable}} stays as it is')}
            checked={resolve}
            onChange={setResolve}
          />
          <Switch
            label={t('Include secret values')}
            hint={t('Turns off when you switch to another request')}
            checked={secrets}
            onChange={onSecrets}
          />
          <hr className={styles.line} />
        </>
      )}
      {target.options.map((spec) => (
        <Option
          key={spec.id}
          spec={spec}
          value={values[spec.id] ?? spec.default}
          onChange={(value) => change(spec.id, value)}
        />
      ))}
      {Object.keys(values).length > 0 && (
        <Button
          size="sm"
          variant="ghost"
          className={styles.reset}
          onClick={() => setAll({ ...all, [target.id]: {} })}
        >
          {t('Reset to defaults')}
        </Button>
      )}
    </div>
  );
}

interface OptionProps {
  spec: OptionSpec;
  value: JsonValue;
  onChange: (value: JsonValue) => void;
}

function Option({ spec, value, onChange }: OptionProps) {
  const id = useId();
  const text = OPTION_TEXTS[spec.id];
  const label = text?.title() ?? spec.id;
  const hint = text?.hint?.();
  if (spec.type === 'toggle') {
    return (
      <div className={styles.row} title={hint}>
        <Switch label={label} checked={value === true} onChange={onChange} />
      </div>
    );
  }
  return (
    <div className={styles.row} title={hint}>
      <label htmlFor={id}>{label}</label>
      {spec.type === 'choice' ? (
        <Select
          plain
          size="sm"
          id={id}
          label={label}
          value={String(value)}
          options={spec.values.map((one) => ({
            value: one,
            label: text?.values?.[one]?.() ?? one,
          }))}
          onChange={onChange}
        />
      ) : (
        <NumberField
          id={id}
          value={Number(value)}
          max={spec.type === 'number' ? spec.max : Number.MAX_SAFE_INTEGER}
          // The engine counts milliseconds, while users think in seconds like cURL's flag.
          scale={spec.id === 'timeout' ? 1000 : 1}
          onChange={onChange}
        />
      )}
    </div>
  );
}

interface NumberProps {
  id: string;
  value: number;
  max: number;
  /** One unit the user types equals this many stored units. Above 1, decimals can be typed. */
  scale: number;
  onChange: (value: number) => void;
}

function NumberField({ id, value, max, scale, onChange }: NumberProps) {
  /** The text being typed, kept apart so `1,` does not turn into `1` at once. */
  const [typed, setTyped] = useState<string | null>(null);
  const extra = scale > 1 ? /[^\d.,]/g : /\D/g;
  return (
    <input
      id={id}
      className={styles.number}
      inputMode={scale > 1 ? 'decimal' : 'numeric'}
      value={typed ?? String(value / scale)}
      onChange={(event) => {
        const text = event.target.value.replace(extra, '');
        setTyped(text);
        const number = Number.parseFloat(text.replace(',', '.')) || 0;
        onChange(Math.min(Math.round(number * scale), max));
      }}
      onBlur={() => setTyped(null)}
    />
  );
}
