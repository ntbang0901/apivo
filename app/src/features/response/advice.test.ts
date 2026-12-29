import { describe, expect, it } from 'vitest';
import type { ResponseView } from '@/engine/api';
import { blankBody, blankField, blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { sendReport } from '../../../tests/report';
import { fillWorld } from '../../../tests/world';
import { undoLast } from '../parts/undo';
import { adviceFor } from './advice';

const answered = (status: number, headers: Record<string, string> = {}) => {
  const { response } = sendReport();
  const rows = Object.entries(headers).map(([name, value]) => ({ name, value, secret: false }));
  return sendReport({ response: { ...(response as ResponseView), status, headers: rows } });
};
const textOf = (...given: Parameters<typeof answered>) => adviceFor('a', answered(...given))?.text;

describe('advice by status code', () => {
  it('success codes have nothing to advise', () => {
    expect(adviceFor('a', answered(200))).toBeNull();
    expect(adviceFor('a', sendReport({ response: null }))).toBeNull();
    // A server's invented code cannot be interpreted.
    expect(adviceFor('a', answered(999))).toBeNull();
  });

  it('every common code has advice', () => {
    const codes = [301, 302, 307, 308, 400, 401, 403, 404, 405, 406, 409, 415, 422, 429, 500, 502];
    expect(codes.filter((code) => !textOf(code))).toEqual([]);
  });

  it('405 offers switching to the method the server accepts', () => {
    fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...blankRequest() } }]);
    const advice = adviceFor('a', answered(405, { Allow: 'post, ,PUT' }));
    expect(advice?.text).toContain('POST, PUT');
    expect(advice?.steps.map(({ label }) => label)).toEqual(['Change to POST', 'Change to PUT']);
    advice?.steps[0]?.run();
    expect(docOf('a')?.doc).toMatchObject({ method: 'POST' });
  });

  it('401 says which sign-in the server wants', () => {
    expect(textOf(401, { 'WWW-Authenticate': 'Digest realm="a"' })).toContain('Digest');
    expect(textOf(401)).toContain('token');
  });

  it('429 and 503 say how long to wait, reading both forms', () => {
    expect(textOf(429, { 'Retry-After': '120' })).toContain('120 seconds');
    expect(textOf(503, { 'Retry-After': 'Wed, 21 Oct 2026 07:28:00 GMT' })).toContain('2026');
    expect(textOf(503, { 'Retry-After': 'mai' })).toContain('Wait a moment');
  });
});

describe('415: convert the body to JSON', () => {
  const sending = (body: Partial<ReturnType<typeof blankBody>>, headers = [] as string[][]) => {
    const doc = blankRequest({
      body: { ...blankBody(), ...body },
      headers: headers.map(([name = '', value = '']) => blankField({ name, value })),
    });
    fillWorld([{ id: 'a', open: true, doc: { kind: 'request', ...doc } }]);
    return adviceFor('a', answered(415))?.steps.find(
      ({ label }) => label === 'Switch the body to JSON',
    );
  };
  const sent = () => {
    const doc = docOf('a')?.doc;
    return doc?.kind === 'request' ? doc : null;
  };

  it('a form becomes an object, turns off a Content-Type forcing another type, and can be undone', async () => {
    const form = [
      blankField({ name: 'sách', value: 'Số đỏ' }),
      blankField({ name: 'tag', value: 'a' }),
      blankField({ name: 'tag', value: 'b' }),
      blankField({ name: 'bỏ', value: 'x', enabled: false }),
    ];
    const step = sending({ type: 'form', form }, [
      ['Content-Type', 'application/x-www-form-urlencoded'],
    ]);
    step?.run();
    expect(sent()?.body.type).toBe('json');
    expect(JSON.parse(sent()?.body.text ?? '')).toEqual({ sách: 'Số đỏ', tag: ['a', 'b'] });
    expect(sent()?.headers[0]?.enabled).toBe(false);
    await undoLast();
    expect(sent()?.body.type).toBe('form');
    expect(sent()?.headers[0]?.enabled).toBe(true);
  });

  it('a whole JSON block pasted into a name cell is used as is', () => {
    const block = '{ "id": 9007199254740993 }';
    sending({ type: 'form', form: [blankField({ name: block })] })?.run();
    expect(sent()?.body.text).toBe(block);
  });

  it('text that is not JSON, or a body already JSON, offers nothing', () => {
    expect(sending({ type: 'text', text: 'xin chào' })).toBeUndefined();
    expect(sending({ type: 'json', text: '{}' })).toBeUndefined();
    expect(sending({ type: 'text', text: '[1]' })).toBeDefined();
  });
});
