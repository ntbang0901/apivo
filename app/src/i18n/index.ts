import type { Language } from '@/engine/api';
import { en } from './en';

/** Câu tiếng Việt là khóa, nên đọc code là thấy ngay chữ trên màn hình. */
export type Dictionary = Record<string, string>;

/** Chỗ điền giá trị, có thể kèm dạng số ít và số nhiều. */
export const PLACE = /(?<!\{)\{(\w+)(?::([^|}]+)\|([^}]+))?\}/g;

const english: Dictionary = { ...en };
let language: Language = 'vi';

export function setLanguage(next: Language): void {
  language = next;
  document.documentElement.lang = next;
}

/** Mỗi tính năng mang theo bản tiếng Anh của mình. */
export function addEnglish(entries: Dictionary): void {
  Object.assign(english, entries);
}

export const englishOf = (text: string): string | undefined => english[text];

/**
 * Chỉ gọi lúc đang vẽ hoặc trong hàm, vì ngôn ngữ có thể đổi khi app đang chạy.
 *
 * Chỗ điền viết là `{count}`. Bản tiếng Anh viết thêm được `{count:tab|tabs}` để chọn số ít hay số nhiều.
 */
export function t(text: string, values?: Record<string, string | number>): string {
  const found = language === 'en' ? (english[text] ?? text) : text;
  if (!values) return found;
  return found.replace(PLACE, (whole, name: string, one?: string, many?: string) => {
    const value = values[name];
    if (value === undefined) return whole;
    if (one === undefined) return String(value);
    return Number(value) === 1 ? one : String(many);
  });
}

/** Câu đã nằm trong dữ liệu thì theo ngôn ngữ lúc nó được ghi, nên so với mọi bản mới nhận ra. */
export function isSaying(text: string, say: () => string): boolean {
  const current = language;
  const versions = (['vi', 'en'] satisfies Language[]).map((one) => {
    language = one;
    return say();
  });
  language = current;
  return versions.includes(text);
}

/**
 * Phần ruột viết câu báo bằng chữ thường để ghép được vào câu khác. Đứng một mình thì chữ đầu phải viết
 * hoa, trừ khi câu mở đầu bằng tên riêng của máy như đường dẫn hay tên trường.
 */
export function sentence(text: string): string {
  return /^\p{Ll}+[\s,]/u.test(text) ? text.charAt(0).toUpperCase() + text.slice(1) : text;
}

export function formatNumber(value: number, digits = 0): string {
  return new Intl.NumberFormat(language, { maximumFractionDigits: digits }).format(value);
}

export function formatDate(at: number, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat(language, options).format(at);
}
