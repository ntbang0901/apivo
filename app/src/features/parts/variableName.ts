import { t } from '@/i18n';

/** Vì sao không dùng được tên này cho biến. Phần ruột cũng từ chối đúng những tên đó khi đổi tên. */
export function nameProblem(name: string): string | null {
  if (/[{}|]/.test(name)) return t('Tên không được có dấu ngoặc nhọn hay dấu gạch đứng');
  return /^[$?]/.test(name.trim()) ? t('Tên không được bắt đầu bằng $ hay ?') : null;
}
