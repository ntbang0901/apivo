import { t } from '@/i18n';

/** Each color reads clearly on light and dark, because it is written to the file and used in both. */
export const COLORS: { value: string; name: () => string }[] = [
  { value: '#e5484d', name: () => t('Red') },
  { value: '#d9680f', name: () => t('Orange') },
  { value: '#a97d00', name: () => t('Yellow') },
  { value: '#2a9957', name: () => t('Green') },
  { value: '#14929e', name: () => t('Teal') },
  { value: '#3d7be8', name: () => t('Blue') },
  { value: '#9259e0', name: () => t('Purple') },
  { value: '#d64592', name: () => t('Pink') },
];
