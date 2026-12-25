import { describe, expect, it } from 'vitest';
import type { Pair, SendReport } from '@/engine/api';
import { fileNameFor } from './save';

const report = (url: string, mime: string, language: string, headers: Pair[] = []) =>
  ({ hops: [{ url }], response: { mime, language, headers } }) as unknown as SendReport;
const disposition = (value: string) =>
  report('https://a.test/x', 'text/plain', 'text', [
    { name: 'Content-Disposition', value, secret: false },
  ]);

describe('fileNameFor', () => {
  it('dùng tên server đặt', () => {
    expect(fileNameFor(disposition('attachment; filename="báo cáo.csv"'))).toBe('báo cáo.csv');
    expect(
      fileNameFor(disposition("attachment; filename=a.txt; filename*=UTF-8''%C3%A1.txt")),
    ).toBe('á.txt');
  });

  it('không cho server ghi ra ngoài thư mục người dùng chọn', () => {
    expect(fileNameFor(disposition('attachment; filename="../../.zshrc"'))).toBe('_.._.zshrc');
    expect(fileNameFor(disposition('attachment; filename=".ssh"'))).toBe('ssh');
  });

  it('không có tên thì lấy theo URL và loại nội dung', () => {
    expect(fileNameFor(report('https://a.test/v1/users?x=1', 'application/json', 'json'))).toBe(
      'users.json',
    );
    expect(fileNameFor(report('https://a.test/logo.png', 'image/png', 'image'))).toBe('logo.png');
    expect(fileNameFor(report('https://a.test/', 'image/webp', 'image'))).toBe('response.webp');
  });
});
