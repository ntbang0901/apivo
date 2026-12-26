import { t } from '@/i18n';
import styles from './ItemName.module.css';

/** Chữ đứng thay cho tên còn trống, ở nơi chỉ nhận chuỗi. */
export const namedOr = (name: string | null | undefined): string => name || t('Chưa đặt tên');

/** Tên một request, folder, collection. Chưa đặt tên thì hiện chữ mờ để dòng không trống. */
export function ItemName({ name }: { name: string | null | undefined }) {
  return name || <span className={styles.unnamed}>{t('Chưa đặt tên')}</span>;
}
