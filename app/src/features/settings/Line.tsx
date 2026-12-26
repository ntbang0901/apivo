import type { ReactNode } from 'react';
import { ResetMark } from '@/features/parts/ResetMark';
import { SettingSearch, useFitsSearch } from '@/features/parts/settingSearch';
import { equal } from '@/state/equal';
import { changeSettings, useDefaultSettings, useSettings } from '@/state/settings';
import { Switch } from '@/ui/Toggle';
import { type SettingPath, titleOf, valueAt, withValue } from './catalog';
import styles from './Line.module.css';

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
  /** Có `of` thì bảng lệnh mở thẳng tới được khối này. */
  of?: SettingPath;
  /** Những chữ tìm ra được khối này, không hiện trên trang. */
  title: string;
  children: ReactNode;
}

/** Nội dung tự do trong trang cài đặt. Khi tìm thì cả khối cùng hiện hoặc cùng ẩn. */
export function Block({ of, title, children }: BlockProps) {
  const name = of ? titleOf(of) : title;
  if (!useFitsSearch(name, title)) return null;
  return (
    <div data-setting={name} className={styles.block}>
      {children}
    </div>
  );
}

interface Props {
  /** Có `of` thì dòng tự có tên, và có nút về mặc định khi giá trị đã bị đổi. */
  of?: SettingPath;
  title?: string;
  hint?: ReactNode;
  /** Tên là một dòng lệnh. */
  mono?: boolean;
  children: ReactNode;
}

/** Một cài đặt: tên và lời giải thích bên trái, chỗ chỉnh bên phải. */
export function Line({ of, title = of ? titleOf(of) : '', hint, mono = false, children }: Props) {
  if (!useFitsSearch(title, typeof hint === 'string' ? hint : '')) return null;
  return (
    <div data-setting={title} className={styles.line}>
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

/** Một cài đặt chỉ có bật và tắt. */
export function FlagLine({ of, hint, disabled = false }: FlagProps) {
  const settings = useSettings();
  const title = titleOf(of);
  if (!useFitsSearch(title, hint)) return null;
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
