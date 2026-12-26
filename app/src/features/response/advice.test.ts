import { describe, expect, it } from 'vitest';
import type { ResponseView } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { adviceFor } from './advice';

const answered = (status: number, headers: Record<string, string> = {}) => {
  const { response } = sendReport();
  const rows = Object.entries(headers).map(([name, value]) => ({ name, value, secret: false }));
  return sendReport({ response: { ...(response as ResponseView), status, headers: rows } });
};
const textOf = (...given: Parameters<typeof answered>) => adviceFor('a', answered(...given))?.text;

describe('lời khuyên theo mã trạng thái', () => {
  it('mã thành công thì không có gì để khuyên', () => {
    expect(adviceFor('a', answered(200))).toBeNull();
    expect(adviceFor('a', sendReport({ response: null }))).toBeNull();
    // Mã server tự chế thì không đoán được ý.
    expect(adviceFor('a', answered(999))).toBeNull();
  });

  it('mọi mã hay gặp đều có lời khuyên', () => {
    const codes = [301, 302, 307, 308, 400, 401, 403, 404, 405, 406, 409, 415, 422, 429, 500, 502];
    expect(codes.filter((code) => !textOf(code))).toEqual([]);
  });

  it('405 đổi được sang đúng method mà server nhận', () => {
    fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest() } }]);
    const advice = adviceFor('a', answered(405, { Allow: 'post, ,PUT' }));
    expect(advice?.text).toContain('POST, PUT');
    expect(advice?.steps.map(({ label }) => label)).toEqual(['Đổi sang POST', 'Đổi sang PUT']);
    advice?.steps[0]?.run();
    expect(docOf('a')?.doc).toMatchObject({ method: 'POST' });
  });

  it('401 nói server đòi kiểu đăng nhập nào', () => {
    expect(textOf(401, { 'WWW-Authenticate': 'Digest realm="a"' })).toContain('Digest');
    expect(textOf(401)).toContain('token');
  });

  it('429 và 503 nói phải chờ bao lâu, đọc được cả hai cách viết', () => {
    expect(textOf(429, { 'Retry-After': '120' })).toContain('120 giây');
    expect(textOf(503, { 'Retry-After': 'Wed, 21 Oct 2026 07:28:00 GMT' })).toContain('2026');
    expect(textOf(503, { 'Retry-After': 'mai' })).toContain('Chờ một lúc');
  });
});
