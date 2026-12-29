import type { CSSProperties } from 'react';
import type { Look } from '@/engine/api';
import { t } from '@/i18n';
import { colorsFor } from '@/styles/look';
import { type Theme, themeName } from '@/styles/themes';
import styles from './LookSample.module.css';

interface Props {
  look: Look;
  theme: Theme;
  name: string;
}

/** A miniature window with the workspace color on a theme, to see even the theme not in use. */
export function LookSample({ look, theme, name }: Props) {
  const colors = { ...theme.colors, ...colorsFor(look, theme) };
  const variables = Object.fromEntries(
    Object.entries(colors).map(([key, value]) => [`--${key}`, value]),
  );
  return (
    <figure className={styles.sample} style={variables as CSSProperties}>
      <div className={styles.window} aria-hidden>
        <div className={styles.bar}>{name}</div>
        <div className={styles.page}>
          <span className={styles.chosen}>{t('Selected')}</span>
          <span className={styles.link}>{t('Link')}</span>
          <span className={styles.button}>{t('Send')}</span>
        </div>
      </div>
      <figcaption>{themeName(theme)}</figcaption>
    </figure>
  );
}
