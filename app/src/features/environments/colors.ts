import { t } from '@/i18n';

/** Mỗi màu đủ rõ trên cả nền sáng lẫn nền tối, vì nó được ghi vào file và dùng cho cả hai. */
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
