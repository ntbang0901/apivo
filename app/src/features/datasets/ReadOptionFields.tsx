import { useState } from 'react';
import type { DatasetLook, ReadOptions } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './AddSourceDialog.module.css';

interface Props {
  look: DatasetLook;
  options: ReadOptions;
  onChange: (options: ReadOptions) => void;
}

const DELIMITERS = [',', ';', '\t', '|'];
const ENCODINGS = ['utf-8', 'windows-1258', 'windows-1252', 'utf-16le', 'utf-16be'];

/** How the file is read. Untouched fields show what the app guessed. */
export function ReadOptionFields({ look, options, onChange }: Props) {
  const csv = { ...look.options.csv, ...options.csv };
  const setCsv = (next: ReadOptions['csv']) =>
    onChange({ ...options, csv: { ...options.csv, ...next } });
  if (look.kind === 'csv') {
    return (
      <div className={styles.options}>
        <Labelled label={t('Delimiter')}>
          <Select
            label={t('Delimiter')}
            size="sm"
            value={csv.delimiter ?? ','}
            onChange={(delimiter) => setCsv({ delimiter })}
            options={DELIMITERS.map((value) => ({
              value,
              label: value === '\t' ? 'Tab' : value,
            }))}
          />
        </Labelled>
        <Labelled label={t('Encoding')}>
          <Select
            label={t('Encoding')}
            size="sm"
            value={csv.encoding ?? 'utf-8'}
            onChange={(encoding) => setCsv({ encoding })}
            options={ENCODINGS.map((value) => ({ value, label: value }))}
          />
        </Labelled>
        <Checkbox
          label={t('First row holds column names')}
          checked={csv.header ?? true}
          onChange={(header) => setCsv({ header })}
        />
      </div>
    );
  }
  if (look.kind === 'json') {
    return <RowsPath look={look} options={options} onChange={onChange} />;
  }
  return (
    <div className={styles.options}>
      <Labelled label={t('Sheet')}>
        <Select
          label={t('Sheet')}
          size="sm"
          value={options.sheet ?? look.options.sheet ?? ''}
          onChange={(sheet) => onChange({ ...options, sheet })}
          options={look.sheets.map((value) => ({ value, label: value }))}
        />
      </Labelled>
      <TextField
        label={t('Skip first rows')}
        size="sm"
        type="number"
        min={0}
        className={styles.small}
        value={options.skip ? String(options.skip) : ''}
        placeholder="0"
        onChange={(typed) => {
          const skip = Math.max(0, Math.floor(Number(typed) || 0));
          const { skip: _, ...rest } = options;
          onChange(skip ? { ...rest, skip } : rest);
        }}
      />
    </div>
  );
}

/** The path to the array applies only on leaving the field, so a half-typed one raises no error. */
function RowsPath({ look, options, onChange }: Props) {
  const [typed, setTyped] = useState(options.json?.rows ?? '');
  const apply = () => {
    const { json: _, ...rest } = options;
    const rows = typed.trim();
    if (rows !== (options.json?.rows ?? '')) onChange(rows ? { ...rest, json: { rows } } : rest);
  };
  return (
    <div className={styles.options}>
      <TextField
        label={t('Path to the array of rows')}
        size="sm"
        mono
        value={typed}
        placeholder={look.options.json?.rows ?? '$'}
        onChange={setTyped}
        onBlur={apply}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
          event.preventDefault();
          apply();
        }}
      />
    </div>
  );
}

function Labelled({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className={styles.labelled}>
      <span aria-hidden>{label}</span>
      {children}
    </div>
  );
}
