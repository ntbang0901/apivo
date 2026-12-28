import { APP_NAME, COMMAND, MANIFEST, SCAN_LIST } from '@/brand/name';
import type { Language } from '@/engine/api';
import { en } from './vi';

/** Câu tiếng Việt là khóa, nên đọc code là thấy ngay chữ trên màn hình. */
export type Dictionary = Record<string, string>;

/**
 * Chỗ điền giá trị, có thể kèm dạng số ít và số nhiều. Hai ngoặc là cách viết biến của người dùng nên giữ
 * nguyên, vì vậy tên biến được điền vào `{{{name}}}`.
 */
export const PLACE = /(?:(?<!\{)|(?<=\{\{))\{(\w+)(?::([^|}]+)\|([^}]+))?\}/g;

/**
 * Hai nghĩa cùng một cách viết thì khóa thêm lời phân biệt sau dấu này, ví dụ `Môi trường§một cái`. Lời đó chỉ
 * để tra bản dịch, không bao giờ hiện ra.
 */
const SENSE = '§';

/** Chỗ điền mà câu nào cũng dùng được, nơi gọi không phải đưa giá trị. */
const BRAND: Record<string, string> = {
  app: APP_NAME,
  cli: COMMAND,
  manifest: MANIFEST,
  scanList: SCAN_LIST,
};

const vietnamese: Dictionary = { ...en };
let language: Exclude<Language, 'system'> = 'vi';

export function setLanguage(next: Language): void {
  language = next === 'system' ? systemLanguage() : next;
  document.documentElement.lang = language;
}

/** App chỉ có hai thứ tiếng, nên máy dùng tiếng nào khác tiếng Việt thì đọc tiếng Anh. */
const systemLanguage = () => (/^vi\b/i.test(navigator.language) ? 'vi' : 'en');

/** Tiếng đang hiện, cho những chữ mà phần ruột phải viết sẵn, ví dụ tên các request trong một mẫu. */
export const currentLanguage = () => language;

/** Mỗi tính năng mang theo bản tiếng Anh của mình. */
export function addVietnamese(entries: Dictionary): void {
  Object.assign(vietnamese, entries);
}

export const vietnameseOf = (text: string): string | undefined => vietnamese[text];

/**
 * Chỉ gọi lúc đang vẽ hoặc trong hàm, vì ngôn ngữ có thể đổi khi app đang chạy.
 *
 * Chỗ điền viết là `{count}`. Bản tiếng Anh viết thêm được `{count:tab|tabs}` để chọn số ít hay số nhiều.
 */
export function t(text: string, values?: Record<string, string | number>): string {
  const translated = language === 'en' ? vietnamese[text] : undefined;
  const found = translated ?? text.split(SENSE, 1).join('');
  return found.replace(PLACE, (whole, name: string, one?: string, many?: string) => {
    const value = values?.[name] ?? BRAND[name];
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

/** `least` là số chữ số lẻ luôn hiện, cho những số đổi liên tục mà không được làm chữ nhảy. */
export function formatNumber(value: number, digits = 0, least = 0): string {
  const options = { maximumFractionDigits: digits, minimumFractionDigits: least };
  return new Intl.NumberFormat(language, options).format(value);
}

export function formatDate(at: number, options: Intl.DateTimeFormatOptions): string {
  return new Intl.DateTimeFormat(language, options).format(at);
}
