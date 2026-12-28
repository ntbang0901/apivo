import type { CSSProperties } from 'react';
import { t } from '@/i18n';
import type { Theme } from '@/styles/themes';
import { MethodLabel } from '@/ui/Labels';
import styles from './ThemeSample.module.css';

const ITEMS = [
  ['GET', 'books'],
  ['POST', 'orders'],
  ['DELETE', 'cart'],
] as const;

/** Cửa sổ thu nhỏ vẽ bằng màu của một theme, không theo theme đang dùng hay màu của workspace. */
export function ThemeSample({ theme }: { theme: Theme }) {
  const variables = Object.fromEntries(
    Object.entries(theme.colors).map(([name, color]) => [`--${name}`, color]),
  );
  return (
    <span className={styles.window} style={variables as CSSProperties} aria-hidden>
      <span className={styles.side}>
        {ITEMS.map(([method, name]) => (
          <span key={method} className={styles.item}>
            <MethodLabel method={method} short column />
            {name}
          </span>
        ))}
      </span>
      <span className={styles.main}>
        <span className={styles.bar}>
          <span className={styles.address}>
            <span className={styles.variable}>{'{{host}}'}</span>/books
          </span>
          <span className={styles.send}>{t('Send')}</span>
        </span>
        <span className={styles.json}>
          {'{\n  '}
          <span className={styles.key}>"title"</span>
          {': '}
          <span className={styles.string}>"Dune"</span>
          {',\n  '}
          <span className={styles.key}>"price"</span>
          {': '}
          <span className={styles.number}>45000</span>
          {',\n  '}
          <span className={styles.key}>"sold"</span>
          {': '}
          <span className={styles.keyword}>true</span>
          {'\n}'}
        </span>
      </span>
    </span>
  );
}
