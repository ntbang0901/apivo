import type { LinkPart } from '@/engine/api';
import { t } from '@/i18n';

/** Tên mà người dùng thấy của từng phần, giống tên các mục của khung soạn. */
export function partName(part: LinkPart): string {
  const names: Record<LinkPart, () => string> = {
    name: () => t('Name'),
    address: () => t('URL'),
    params: () => t('Params'),
    auth: () => t('Authorization'),
    headers: () => t('Headers'),
    body: () => t('Body'),
    // Bảng Kiểm tra đi cùng script, nên lấy lại phần này là lấy lại cả hai.
    scripts: () => t('Scripts and Checks'),
    settings: () => t('Settings'),
    docs: () => t('Docs'),
    examples: () => t('Examples'),
  };
  return names[part]();
}
