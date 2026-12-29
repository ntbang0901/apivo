import { t } from '@/i18n';

/**
 * Ready accent colors for workspaces. No red, reserved for production and errors; no orange, the app's color.
 */
export const ACCENTS: { value: string; name: () => string }[] = [
  { value: '#1f74d1', name: () => t('Blue') },
  { value: '#5f56d8', name: () => t('Indigo') },
  { value: '#8e4ec6', name: () => t('Purple') },
  { value: '#c53a8c', name: () => t('Pink') },
  { value: '#5b6b80', name: () => t('Slate') },
  { value: '#8a6d00', name: () => t('Ochre') },
  { value: '#2c7a3f', name: () => t('Green') },
  { value: '#0f7f80', name: () => t('Teal') },
];
