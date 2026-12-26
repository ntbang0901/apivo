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
    scripts: () => t('Scripts'),
    settings: () => t('Cài đặt'),
    docs: () => t('Tài liệu'),
    examples: () => t('Ví dụ'),
  };
  return names[part]();
}
