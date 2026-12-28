import { formatNumber, t } from '@/i18n';

/** Một chỗ trong ô nhập sẽ làm request hỏng, hoặc mắt không thấy được. */
export interface Flaw {
  from: number;
  to: number;
  text: string;
  /** Cả ô sau khi sửa hộ. `null` khi không đoán được người dùng muốn viết gì. */
  fixed: string | null;
}

/** Không chiếm chỗ nào trên màn hình. Hai ký tự nối của emoji và chữ Ba Tư không nằm ở đây. */
export const INVISIBLE = '\\u00ad\\u200b\\u2060\\ufeff';
/** Trông y hệt dấu cách thường. */
export const ODD_SPACE = '\\u00a0\\u1680\\u2000-\\u200a\\u202f\\u205f\\u3000';
const CONTROL = '\\u0000-\\u0008\\u000a-\\u001f\\u007f';

const all = (chars: string) => new RegExp(`[${chars}]`, 'g');

export function charName(char: string): string {
  const code = `U+${(char.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, '0')}`;
  if (char === ' ') return t('a space');
  if (char === '\n' || char === '\r') return t('a line break');
  if (all(INVISIBLE).test(char)) return t('an invisible character {code}', { code });
  if (all(ODD_SPACE).test(char)) return t('an unusual space {code}', { code });
  if (all(CONTROL).test(char)) return t('a control character {code}', { code });
  return `“${char}”`;
}

/** Bỏ ký tự vô hình, đổi khoảng trắng đặc biệt và chỗ xuống dòng thành dấu cách thường. */
const cleaned = (text: string) =>
  text
    .replace(/\s*[\r\n]+\s*/g, ' ')
    .replace(all(INVISIBLE + CONTROL), '')
    .replace(all(ODD_SPACE), ' ')
    .trim();

function find(text: string, wanted: RegExp): { at: number; char: string } | null {
  // Tên biến không đi ra ngoài, nên những gì nằm trong `{{…}}` không tính.
  const outside = text.replace(/\{\{[^{}]*\}\}/g, (place) => 'x'.repeat(place.length));
  const at = outside.search(wanted);
  return at < 0 ? null : { at, char: String.fromCodePoint(text.codePointAt(at) ?? 0) };
}

function flawAt(
  { at, char }: { at: number; char: string },
  describe: (values: { what: string; at: string }) => string,
  fixed: string | null,
): Flaw {
  const text = describe({ what: charName(char), at: formatNumber(at + 1) });
  return { from: at, to: at + char.length, text, fixed };
}

/** Ký tự mắt không phân biệt được, thường lọt vào khi chép từ trang web hay file Word. */
export function hiddenFlaw(value: string): Flaw | null {
  const found = find(value, all(INVISIBLE + ODD_SPACE + CONTROL));
  if (!found) return null;
  return flawAt(found, (values) => t('There is {what} at position {at}.', values), cleaned(value));
}

/** Mọi thứ ngoài những ký tự mà HTTP cho phép trong tên header. */
const NOT_TOKEN = /[^!#$%&'*+\-.^_`|~\w]/u;

export function headerNameFlaw(name: string): Flaw | null {
  const start = name.length - name.trimStart().length;
  const found = find(name.trim(), NOT_TOKEN);
  if (!found) return null;
  const fixed = cleaned(name)
    .replace(/[\s:]+$/, '')
    .replace(/ +/g, '-');
  return flawAt(
    { ...found, at: start + found.at },
    (values) => t("A header name can't contain {what}, at position {at}.", values),
    // Tên có `{{biến}}` thì sửa hộ có thể đụng tới tên biến.
    fixed && !/[{}]/.test(name) && !NOT_TOKEN.test(fixed) ? fixed : null,
  );
}

/** Ngoài khoảng này thì mỗi server đọc một kiểu, ví dụ chữ tiếng Việt có dấu chồng. */
const UNREADABLE = /[^\t\x20-\x7e\x80-\xff]/u;

export function headerValueFlaw(value: string): Flaw | null {
  const refused = find(value, /[\r\n\0]/);
  if (!refused) return hiddenFlaw(value) ?? unreadable(value);
  return flawAt(
    refused,
    (values) => t("The header value has {what} at position {at}, so it can't be sent.", values),
    cleaned(value),
  );
}

function unreadable(value: string): Flaw | null {
  const found = find(value, UNREADABLE);
  if (!found) return null;
  return flawAt(
    found,
    (values) =>
      t('The header value has {what} at position {at}, which many servers cannot read.', values),
    null,
  );
}

export function urlFlaw(url: string): Flaw | null {
  const [scheme] = /^\s*[a-z]+:\/\/\/*(?=[?#:])/i.exec(url) ?? [];
  if (scheme === undefined) return hiddenFlaw(url);
  const text = t('The URL is missing a host at position {at}.', { at: scheme.length + 1 });
  return { from: scheme.length, to: scheme.length + 1, text, fixed: null };
}
