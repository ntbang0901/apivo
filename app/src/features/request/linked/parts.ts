import type { LinkPart } from '@/engine/api';
import { t } from '@/i18n';

/** Tên mà người dùng thấy của từng phần, giống tên các mục của khung soạn. */
export function partName(part: LinkPart): string {
  const names: Record<LinkPart, () => string> = {
    name: () => t('Tên'),
    address: () => t('Địa chỉ'),
    params: () => t('Params'),
    auth: () => t('Xác thực'),
    headers: () => t('Headers'),
    body: () => t('Body'),
    // Bảng Kiểm tra đi cùng script, nên lấy lại phần này là lấy lại cả hai.
    scripts: () => t('Scripts và Kiểm tra'),
    settings: () => t('Cài đặt'),
    docs: () => t('Tài liệu'),
    examples: () => t('Ví dụ'),
  };
  return names[part]();
}
