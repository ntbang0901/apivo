import { t } from '@/i18n';

/** Vì sao không dùng được tên này cho biến. Phần ruột cũng từ chối đúng những tên đó khi đổi tên. */
export function nameProblem(name: string): string | null {
  if (/[{}|]/.test(name)) return t('The name cannot contain braces or a pipe');
  return /^[$?]/.test(name.trim()) ? t('The name cannot start with $ or ?') : null;
}
