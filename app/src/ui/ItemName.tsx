import { t } from '@/i18n';
import styles from './ItemName.module.css';

/** Text standing in for an empty name, where only a string is accepted. */
export const namedOr = (name: string | null | undefined): string => name || t('Untitled');

/** The name of a request, folder or collection. Unnamed, it shows faded text so the row is not empty. */
export function ItemName({ name }: { name: string | null | undefined }) {
  return name || <span className={styles.unnamed}>{t('Untitled')}</span>;
}
