// Đổi những gì Postman hay Newman báo ra về cùng một dạng với tests/postman/shown.rs.
import { types } from 'node:util';

/** Cổng do hệ điều hành cấp nên mỗi lần một khác; ghi ra file thì đổi thành số cố định. */
const PORT = '4242';

/** Chỉ đổi khi cổng đứng riêng, không phải một đoạn của số dài hơn. Số 0 thừa ở đầu cổng thì giữ lại. */
export function withoutPort(value, port) {
  const text = JSON.stringify(value, (_key, item) => (typeof item === 'string' ? item.toWellFormed() : item));
  return JSON.parse(text.replaceAll(new RegExp(`(?<!\\d)(0*)${port}(?!\\d)`, 'g'), (_all, zeros) => zeros + PORT));
}

// Header mỗi chương trình tự thêm, giá trị mang tên của nó hoặc ngẫu nhiên. Người viết ca tự gõ thì vẫn so.
const OWN = { 'user-agent': /^PostmanRuntime\//, 'postman-token': /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/ };

export function request({ line, headers, body }) {
  const type = headers.find(([name]) => name.toLowerCase() === 'content-type')?.[1] ?? '';
  const boundary = /boundary="?([^";]+)/.exec(type)?.[1];
  const hide = (text) => (boundary ? text.replaceAll(boundary, '__BOUNDARY__') : text);
  const isShown = ([name, value]) => {
    const key = name.toLowerCase();
    return key !== 'x-random' && !(boundary && key === 'content-length') && !OWN[key]?.test(value);
  };
  const bytes = Buffer.from(hide(body.toString('latin1')), 'latin1');
  const text = bytes.toString();
  return {
    line,
    headers: headers.filter(isShown).map(([name, value]) => [name, hide(value)]),
    body: Buffer.from(text).equals(bytes) ? text : { base64: bytes.toString('base64') },
  };
}

/** Script ném được cả giá trị không phải Error, ví dụ một chuỗi. */
export function failure(error) {
  if (typeof error !== 'object' || error === null) return { name: 'Error', message: String(error) };
  return { name: error.name ?? 'Error', message: error.message ?? JSON.stringify(error) };
}

export function test(item, { name, status, error }) {
  return { item, name, status, error: error ? failure(error) : null };
}

/**
 * Một giá trị của console, theo dạng JSON mà s1post đưa ra ngoài. Cố ý không dùng lại inspect.js của s1post: dùng chung
 * thì chỗ sai trong file đó không bao giờ hiện ra khi so.
 */
export function printed(value, above = []) {
  switch (typeof value) {
    case 'undefined':
    case 'symbol':
      return String(value);
    case 'bigint':
      return `${value}n`;
    case 'number':
      return Number.isFinite(value) ? value : String(value);
    case 'object':
      break;
    default:
      return value;
  }
  if (value === null) return null;
  if (above.includes(value)) return '[Circular]';
  const inner = (item) => printed(item, [...above, value]);
  if (Array.isArray(value)) return Array.from(value, inner);
  if (types.isDate(value)) return Number.isNaN(value.getTime()) ? 'Invalid Date' : value.toISOString();
  if (types.isRegExp(value)) return String(value);
  if (types.isMap(value)) return { type: 'Map', entries: Array.from(value, ([key, item]) => [inner(key), inner(item)]) };
  if (types.isSet(value)) return { type: 'Set', values: Array.from(value, inner) };
  if (types.isTypedArray(value)) return { type: value[Symbol.toStringTag], data: Array.from(value, inner) };
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, inner(item)]));
}

/** Cảnh báo "sắp bỏ" của Postman không có nghĩa gì với s1post. */
export const isOwnAdvice = (level, values) => level === 'warn' && String(values[0]).startsWith('Using "');

export function variables(list) {
  const all = Array.isArray(list) ? list : ((list?.values ?? list)?.all?.() ?? []);
  return all.map(({ key, value, disabled }) => ({ key, value: value === undefined ? null : asJson(value), ...(disabled && { disabled }) }));
}

/** Như lúc ghi ra file, trừ object trỏ vòng: JSON không ghi được nó nhưng Postman vẫn giữ trong biến. */
function asJson(value) {
  try {
    return JSON.parse(JSON.stringify(value) ?? 'null');
  } catch {
    return printed(value);
  }
}

/** Biến viết gọn dạng object thành mảng. Kiểu và giá trị để nguyên, vì đọc kiểu là việc của bên được so. */
export const listed = (from) => (Array.isArray(from) ? from : Object.entries(from ?? {}).map(([key, value]) => ({ key, value })));
