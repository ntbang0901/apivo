import type { PayloadKind } from '@/engine/api';

/** Số byte trên một dòng hex, như phần ruột viết. */
const ROW = 16;
const CHUNK = 32_768;

export const isBinary = (kind: PayloadKind): boolean => kind === 'hex' || kind === 'base64';

function bytesOf(kind: PayloadKind, text: string): Uint8Array {
  if (kind === 'hex') {
    const pairs = text.match(/[0-9a-f]{2}/gi) ?? [];
    return Uint8Array.from(pairs, (pair) => Number.parseInt(pair, 16));
  }
  if (kind === 'base64') return Uint8Array.from(atob(text), (char) => char.charCodeAt(0));
  return new TextEncoder().encode(text);
}

function written(kind: PayloadKind, bytes: Uint8Array): string {
  if (kind === 'hex') {
    const rows: string[] = [];
    for (let at = 0; at < bytes.length; at += ROW) {
      const row = Array.from(bytes.subarray(at, at + ROW));
      rows.push(row.map((byte) => byte.toString(16).padStart(2, '0')).join(' '));
    }
    return rows.join('\n');
  }
  if (kind === 'base64') {
    const parts: string[] = [];
    for (let at = 0; at < bytes.length; at += CHUNK) {
      parts.push(String.fromCharCode(...bytes.subarray(at, at + CHUNK)));
    }
    return btoa(parts.join(''));
  }
  return new TextDecoder().decode(bytes);
}

/** Nội dung đang viết theo kiểu `from`, xem theo kiểu `to`. Các kiểu chữ dùng chung một chuỗi. */
export function viewedAs(from: PayloadKind, text: string, to: PayloadKind): string {
  const isSameText = !isBinary(from) && !isBinary(to);
  return isSameText || from === to ? text : written(to, bytesOf(from, text));
}
