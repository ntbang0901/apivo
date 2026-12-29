import clsx from 'clsx';
import type { ReactNode } from 'react';
import { ResetMark } from '@/features/parts/ResetMark';
import { SettingSearch, useFitsSearch } from '@/features/parts/settingSearch';
import { saidIn } from '@/i18n';
import { equal } from '@/state/equal';
import { changeSettings, useDefaultSettings, useSettings } from '@/state/settings';
import { Switch } from '@/ui/Toggle';
import { type SettingPath, titleOf, valueAt, withValue } from './catalog';
import styles from './Line.module.css';
import { wordsOfRow } from './rows';

export function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <SettingSearch place={title ?? ''}>
      <section className={styles.group} aria-label={title}>
        {title && <h3 className={styles.title}>{title}</h3>}
        {children}
      </section>
    </SettingSearch>
  );
}

interface BlockProps {
  /** With `of`, the command palette can open straight to this block. */
  of?: SettingPath;
  /** Words that find this block, not shown on the page. */
  title: string;
  children: ReactNode;
}

/** Free content in a settings page. When searching the whole block shows or hides together. */
export function Block({ of, title, children }: BlockProps) {
  const name = of ? titleOf(of) : title;
  if (!useFitsSearch(name, `${title} ${original(of)}`)) return null;
  return (
    <div data-setting={name} className={styles.block}>
      {children}
    </div>
  );
}

/** Guides and coworkers name a setting in English, so that finds it whatever language is on screen. */
const original = (of: SettingPath | undefined) => (of ? saidIn('en', () => titleOf(of)) : '');

interface Props {
  /** With `of`, the row names itself and has a reset button when the value was changed. */
  of?: SettingPath;
  title?: string;
  hint?: ReactNode;
  /** The name is a command name. */
  mono?: boolean;
  /** The control is a block of text, so it goes below the name sooner. */
  wide?: boolean;
  children: ReactNode;
}

/** One setting: name and explanation on the left, control on the right. */
export function Line({
  of,
  title = of ? titleOf(of) : '',
  hint,
  mono = false,
  wide = false,
  children,
}: Props) {
  const words = `${typeof hint === 'string' ? hint : ''} ${wordsOfRow(title)} ${original(of)}`;
  if (!useFitsSearch(title, words)) return null;
  return (
    <div data-setting={title} className={clsx(styles.line, wide && styles.wide)}>
      {of && <Changed of={of} />}
      <div className={styles.words}>
        {mono ? <code className="mono selectable">{title}</code> : title}
        {hint && <span className={styles.hint}>{hint}</span>}
      </div>
      <div className={styles.control}>{children}</div>
    </div>
  );
}

interface FlagProps {
  of: SettingPath;
  hint?: string;
  disabled?: boolean;
}

/** An on/off setting. */
export function FlagLine({ of, hint, disabled = false }: FlagProps) {
  const settings = useSettings();
  const title = titleOf(of);
  if (!useFitsSearch(title, `${hint ?? ''} ${original(of)}`)) return null;
  return (
    <div data-setting={title} className={styles.switch}>
      <Changed of={of} />
      <Switch
        label={title}
        hint={hint}
        checked={valueAt(settings, of) === true}
        disabled={disabled}
        onChange={(on) => changeSettings(withValue(settings, of, on))}
      />
    </div>
  );
}

function Changed({ of }: { of: SettingPath }) {
  const settings = useSettings();
  const defaults = useDefaultSettings();
  const standard = defaults && valueAt(defaults, of);
  if (!defaults || equal(valueAt(settings, of), standard)) return null;
  return (
    <ResetMark
      name={titleOf(of)}
      onReset={() => changeSettings(withValue(settings, of, standard))}
    />
  );
}
