import { t } from '@/i18n';

/** Mỗi màu đủ rõ trên cả nền sáng lẫn nền tối, vì nó được ghi vào file và dùng cho cả hai. */
export const COLORS: { value: string; name: () => string }[] = [
  { value: '#e5484d', name: () => t('Đỏ') },
  { value: '#d9680f', name: () => t('Cam') },
  { value: '#a97d00', name: () => t('Vàng') },
  { value: '#2a9957', name: () => t('Lục') },
  { value: '#14929e', name: () => t('Ngọc') },
  { value: '#3d7be8', name: () => t('Lam') },
  { value: '#9259e0', name: () => t('Tím') },
  { value: '#d64592', name: () => t('Hồng') },
];
