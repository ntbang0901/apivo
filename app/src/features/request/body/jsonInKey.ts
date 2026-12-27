import type { BodyDoc } from '@/engine/api';

/** Biến đứng ngoài ngoặc kép làm JSON không đọc được, nên thay tạm bằng một số. */
const BARE = /("(?:[^"\\]|\\.)*")|\{\{[^{}]*\}\}/g;

/**
 * Cả khối JSON bị dán vào ô tên của body dạng form: đúng một dòng có chữ, ô giá trị trống, ô tên là
 * object hay mảng JSON. Trả về khối đó đúng nguyên văn.
 */
export function jsonInKey(body: BodyDoc): string | null {
  if (body.type !== 'form' && body.type !== 'multipart') return null;
  const rows =
    body.type === 'form'
      ? body.form.map((row) => ({ name: row.name, value: row.value ?? '' }))
      : body.parts.map((part) => ({ name: part.name, value: part.value + part.files.join('') }));
  const written = rows.filter(({ name, value }) => name || value);
  const [only] = written;
  if (written.length !== 1 || !only || only.value || !/^\s*[{[]/.test(only.name)) return null;
  try {
    JSON.parse(only.name.replace(BARE, (_, quoted) => quoted ?? '0'));
    return only.name;
  } catch {
    return null;
  }
}
