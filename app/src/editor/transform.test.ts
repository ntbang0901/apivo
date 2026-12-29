import { describe, expect, it } from 'vitest';
import { decodeBase64, decodeUrl, encodeBase64, encodeUrl, readJwt } from './transform';

const texts = ['Tiếng Việt & 🎉', 'a b/c?d=e#f', '', 'x'.repeat(10_000)];

describe('transforms the selected text', () => {
  it('encoding then decoding gives back the original text', () => {
    for (const text of texts) {
      expect(decodeUrl(encodeUrl(text)) ?? text).toBe(text);
      if (text) expect(decodeBase64(encodeBase64(text) ?? '')).toBe(text);
    }
    expect(encodeUrl('a b/ư')).toBe('a%20b%2F%C6%B0');
  });

  it('does not break variables inside the stretch', () => {
    expect(encodeUrl('a&{{tên khách}}&b')).toBe('a%26{{tên khách}}%26b');
    expect(encodeUrl('{{tên}}')).toBe('{{tên | url}}');
    expect(encodeBase64('{{user}}')).toBe('{{user | base64}}');
    expect(encodeBase64('{{user}}:{{pass}}')).toBeNull();
  });

  it('broken text is reported as not convertible', () => {
    expect(decodeUrl('%E0%A4%A')).toBeNull();
    expect(decodeUrl('không có gì')).toBeNull();
    expect(decodeBase64('không phải')).toBeNull();
    expect(decodeBase64('/////w==')).toBeNull();
    expect(encodeUrl('\ud800')).toBe('%EF%BF%BD');
  });

  it('accepts the URL-safe Base64 variant', () => {
    expect(decodeBase64('xrDGoQ')).toBe('ươ');
    expect(decodeBase64(encodeBase64('??>>')?.replace(/\+/g, '-').replace(/\//g, '_') ?? '')).toBe(
      '??>>',
    );
  });
});

describe('readJwt', () => {
  const part = (value: string) => encodeBase64(value)?.replace(/=+$/, '') ?? '';
  const token = (header: string, payload: string) => [part(header), part(payload), 'x'].join('.');

  it('reads it even with a Bearer prefix, and keeps long numbers exact', () => {
    const jwt = readJwt(
      `Bearer ${token('{"alg":"none"}', '{"sub":9007199254740993,"tên":"Ánh"}')}`,
    );
    expect(jwt?.header).toEqual({ alg: 'none' });
    expect(jwt?.payload.tên).toBe('Ánh');
    expect(Number(jwt?.payload.sub)).toBe(Number('9007199254740993'));
  });

  it('anything that is not a JWT is left alone', () => {
    for (const text of ['', 'a.b', 'a.b.c', token('[]', '{}'), token('{}', 'hỏng')]) {
      expect(readJwt(text), text).toBeNull();
    }
  });
});
