import { useId } from 'react';
import type { JsonValue, OptionSpec } from '@/engine/api';
import { Select } from '@/ui/Select';
import { Field, NumberField, TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import styles from './OptionFields.module.css';

/** Names and explanations of options, by the `id` the engine gives. */
export type OptionTexts = Record<
  string,
  { title: () => string; hint?: () => string; values?: Record<string, () => string> }
>;

interface Props {
  specs: OptionSpec[];
  texts: OptionTexts;
  values: Record<string, JsonValue | undefined>;
  onChange: (id: string, value: JsonValue) => void;
}

/** Draws the options the engine describes, for example how to generate code or import a format. */
export function OptionFields({ specs, texts, values, onChange }: Props) {
  return (
    <div className={styles.fields}>
      {specs.map((spec) => (
        <OptionField
          key={spec.id}
          spec={spec}
          text={texts[spec.id]}
          value={values[spec.id] ?? spec.default}
          onChange={(value) => onChange(spec.id, value)}
        />
      ))}
    </div>
  );
}

interface FieldProps {
  spec: OptionSpec;
  text: OptionTexts[string] | undefined;
  value: JsonValue;
  onChange: (value: JsonValue) => void;
}

function OptionField({ spec, text, value, onChange }: FieldProps) {
  const id = useId();
  const label = text?.title() ?? spec.id;
  const hint = text?.hint?.();
  switch (spec.type) {
    case 'toggle':
      return <Switch label={label} hint={hint} checked={value === true} onChange={onChange} />;
    case 'number':
      return (
        <NumberField
          label={label}
          hint={hint}
          value={Number(value)}
          max={spec.max}
          onChange={(next) => onChange(next ?? spec.default)}
        />
      );
    case 'choice':
      return (
        <Field id={id} label={label} hint={hint}>
          <Select
            id={id}
            label={label}
            value={String(value)}
            options={spec.values.map((one) => ({
              value: one,
              label: text?.values?.[one]?.() ?? one,
            }))}
            onChange={onChange}
          />
        </Field>
      );
    case 'text':
      return <TextField label={label} hint={hint} value={String(value)} onChange={onChange} />;
  }
}
