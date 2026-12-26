import { t } from '@/i18n';

/** Màu nhấn có sẵn cho workspace. Không có đỏ, vì đỏ dành cho môi trường chạy thật và cho lỗi. */
export const ACCENTS: { value: string; name: () => string }[] = [
  { value: '#1f74d1', name: () => t('Lam') },
  { value: '#5f56d8', name: () => t('Chàm') },
  { value: '#8e4ec6', name: () => t('Tím') },
  { value: '#c53a8c', name: () => t('Hồng') },
  { value: '#b45f06', name: () => t('Cam đất') },
  { value: '#8a6d00', name: () => t('Vàng nâu') },
  { value: '#2c7a3f', name: () => t('Lục') },
  { value: '#0f7f80', name: () => t('Ngọc') },
];
