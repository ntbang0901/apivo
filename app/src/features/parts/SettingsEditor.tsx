import clsx from 'clsx';
import { RotateCcw } from 'lucide-react';
import type { ReactNode } from 'react';
import type { HttpChoice, ParentLevel, SendSettings, UrlRules } from '@/engine/api';
import { t } from '@/i18n';
import { equal } from '@/state/equal';
import { inheritedSetting, useAppSend } from '@/state/inherited';
import { useDefaultSettings } from '@/state/settings';
import { IconButton } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { NumberField, TextField } from '@/ui/TextField';
import { Checkbox, Switch } from '@/ui/Toggle';
import { ResetMark } from './ResetMark';
import styles from './SettingsEditor.module.css';
import {
  HTTP_VERSIONS,
  SETTING_GROUPS,
  type SettingRow,
  TLS_VERSIONS,
  URL_RULES,
} from './sendSettings';
import { SettingSearch, useFitsSearch } from './settingSearch';

interface Props {
  settings: SendSettings;
  onChange: (settings: SendSettings) => void;
  /** The levels above. Missing means the app's global settings are being edited. */
  levels?: ParentLevel[];
  /** A part only one item kind has, placed last. */
  children?: ReactNode;
  /** Only these fields, for an item kind that cannot use them all. */
  only?: readonly (keyof SendSettings)[];
}

type Change = (change: Partial<SendSettings>) => void;

/** How to send: of a request, folder, collection, or the app's default. */
export function SettingsEditor({ settings, onChange, levels, only, children }: Props) {
  const change: Change = (some) => onChange({ ...settings, ...some });
  const groups = SETTING_GROUPS.map(({ title, rows }) => ({
    title,
    rows: only ? rows.filter((row) => only.includes(fieldOf(row))) : rows,
  })).filter(({ rows }) => rows.length);
  return (
    <div className={clsx(styles.editor, !levels && styles.app)}>
      {groups.map(({ title, rows }) => (
        <SettingSearch key={title()} place={title()}>
          <section className={styles.group}>
            <h3 className={styles.title}>{title()}</h3>
            {rows.map((row) => (
              <Row
                key={row.title()}
                row={row}
                settings={settings}
                change={change}
                levels={levels}
              />
            ))}
          </section>
        </SettingSearch>
      ))}
      {children}
    </div>
  );
}

interface RowProps {
  row: SettingRow;
  settings: SendSettings;
  change: Change;
  levels: ParentLevel[] | undefined;
}

function Row({ row, settings, change, levels }: RowProps) {
  const app = useAppSend();
  const label = row.title();
  const field = fieldOf(row);
  const from = levels && inheritedSetting(levels, app, field);
  // The legacy URL handler always encodes, so the auto-encode switch has no effect.
  const rules = settings.urlRules ?? (levels && inheritedSetting(levels, app, 'urlRules').value);
  const locked = field === 'encodeUrl' && rules === 'old';
  const hint = locked ? t('The old rules always encode') : row.hint?.();
  const own = settings[field];
  const standard = useDefaultSettings()?.send[field];
  const fits = useFitsSearch(label, hint);
  const isOwn = levels !== undefined && own !== null && !equal(own, []);
  const props = {
    label,
    own: locked ? true : own,
    inherited: from?.value ?? null,
    canInherit: levels !== undefined,
    disabled: locked,
  };
  if (!fits) return null;
  const mark = !levels && standard !== undefined && !equal(own, standard) && (
    <ResetMark name={label} onReset={() => change({ [field]: standard })} />
  );
  if (!levels && row.kind === 'flag') {
    return (
      <div className={styles.flag} data-setting={label}>
        {mark}
        <Switch
          label={label}
          hint={hint}
          checked={locked || own === true}
          disabled={locked}
          onChange={(value) => change({ [field]: value })}
        />
      </div>
    );
  }
  return (
    <Line
      label={label}
      hint={hint}
      mark={mark}
      from={isOwn ? null : (from?.from?.name ?? null)}
      reset={isOwn ? () => change({ [field]: Array.isArray(own) ? [] : null }) : null}
    >
      {row.kind === 'flag' && (
        <Choice
          {...props}
          options={[
            { value: true, label: t('On') },
            { value: false, label: t('Off') },
          ]}
          onChange={(value) => change({ [field]: value })}
        />
      )}
      {row.kind === 'http' && (
        <Choice
          {...props}
          options={[{ value: 'auto', label: t('Automatic') }, ...HTTP_VERSIONS]}
          onChange={(value) => change({ httpVersion: value as HttpChoice | null })}
        />
      )}
      {row.kind === 'urlRules' && (
        <Choice
          {...props}
          options={URL_RULES.map(({ value, label }) => ({ value, label: label() }))}
          onChange={(value) => change({ urlRules: value as UrlRules | null })}
        />
      )}
      {row.kind === 'number' && (
        <NumberField
          label={label}
          showLabel={false}
          value={own as number | null}
          {...(row.unit ? { unit: row.unit } : {})}
          placeholder={from ? String(from.value ?? 0) : '0'}
          onChange={(value) => change({ [field]: levels ? value : (value ?? 0) })}
        />
      )}
      {row.kind === 'tls' && (
        <TlsVersions
          disabled={isOwn || !from ? settings.disabledTls : (from.value as string[])}
          onChange={(disabledTls) => change({ disabledTls })}
        />
      )}
      {row.kind === 'ciphers' && (
        <TextField
          label={label}
          showLabel={false}
          mono
          value={settings.ciphers.join(', ')}
          placeholder={from ? (from.value as string[]).join(', ') : undefined}
          onChange={(text) => change({ ciphers: splitList(text) })}
        />
      )}
    </Line>
  );
}

export function fieldOf(row: SettingRow): keyof SendSettings {
  if (row.kind === 'http') return 'httpVersion';
  if (row.kind === 'urlRules') return 'urlRules';
  if (row.kind === 'tls') return 'disabledTls';
  if (row.kind === 'ciphers') return 'ciphers';
  return row.key;
}

/** A comma just typed has to stay so the next name can be typed. */
const splitList = (text: string) => (text.trim() ? text.split(',').map((name) => name.trim()) : []);

interface LineProps {
  label: string;
  hint: string | undefined;
  /** The differs-from-default mark, only when editing global settings. */
  mark: ReactNode;
  from: string | null;
  reset: (() => void) | null;
  children: ReactNode;
}

function Line({ label, hint, mark, from, reset, children }: LineProps) {
  return (
    <div className={styles.row} data-setting={label}>
      {mark}
      <div className={styles.words}>
        <span>{label}</span>
        {hint && <span className={styles.hint}>{hint}</span>}
        {from && <span className={styles.hint}>{t('From {name}', { name: from })}</span>}
      </div>
      <div className={styles.control}>{children}</div>
      <span className={styles.reset}>
        {reset && (
          <IconButton
            label={t('Clear the override: {name}', { name: label })}
            icon={RotateCcw}
            size="sm"
            onClick={reset}
          />
        )}
      </span>
    </div>
  );
}

interface ChoiceProps {
  label: string;
  own: unknown;
  inherited: unknown;
  canInherit: boolean;
  disabled: boolean;
  options: { value: string | boolean; label: string }[];
  onChange: (value: string | boolean | null) => void;
}

function Choice({ label, own, inherited, canInherit, disabled, options, onChange }: ChoiceProps) {
  const now = options.find(({ value }) => value === inherited)?.label ?? '';
  return (
    <Select<string | boolean | null>
      label={label}
      disabled={disabled}
      value={own as string | boolean | null}
      options={[
        ...(canInherit ? [{ value: null, label: t('Default: {value}', { value: now }) }] : []),
        ...options,
      ]}
      onChange={onChange}
    />
  );
}

function TlsVersions({
  disabled,
  onChange,
}: {
  disabled: string[];
  onChange: (disabled: string[]) => void;
}) {
  return (
    <div className={styles.versions}>
      {TLS_VERSIONS.map(({ value, label }) => (
        <Checkbox
          key={value}
          label={label}
          checked={!disabled.includes(value)}
          disabled={!disabled.includes(value) && disabled.length === TLS_VERSIONS.length - 1}
          onChange={(on) =>
            onChange(on ? disabled.filter((one) => one !== value) : [...disabled, value])
          }
        />
      ))}
    </div>
  );
}
