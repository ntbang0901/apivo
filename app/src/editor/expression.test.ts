import { describe, expect, it } from 'vitest';
import type { VariableFunction } from '@/engine/api';
import { plainName, readExpression } from './expression';

const functions: VariableFunction[] = ['base64', 'sha256', 'hmacSha256', 'hex'].map((name) => ({
  name,
  args: '',
  about: '',
}));
const read = (text: string) => readExpression(text, functions);

describe('readExpression', () => {
  it('an ordinary variable name is left alone, however unusual its accents', () => {
    for (const name of ['host', ' y ', '$guid', "Today's", 'a (b)', 'giá | cũ của em', '']) {
      expect(read(name), name).toBeNull();
    }
  });

  it('reads the functions and every variable inside them', () => {
    expect(read('token | hmacSha256(khóa ký) | hex')).toEqual({
      source: { kind: 'variable', name: 'token' },
      calls: ['hmacSha256(khóa ký)', 'hex'],
      variables: ['token', 'khóa ký'],
      strange: null,
    });
    expect(read("a | hmacSha256('x|y, z')")?.variables).toEqual(['a']);
    expect(read('a | bam')?.strange).toBe('bam');
  });

  it('a prompt: choices are told apart from functions', () => {
    expect(read('?Kho|HN|SG')).toMatchObject({ source: { name: 'Kho', masked: false }, calls: [] });
    expect(read('?*Mật khẩu | sha256')).toMatchObject({
      source: { name: 'Mật khẩu', masked: true },
      calls: ['sha256'],
    });
    expect(read('?Mã=123|base64')?.calls).toEqual([]);
    expect(read('?')).toBeNull();
  });

  it('files and responses of other requests', () => {
    expect(read("$file('./khóa.txt') | base64")?.source).toEqual({
      kind: 'file',
      path: './khóa.txt',
    });
    expect(read("$response('Đăng nhập #1a2b3c4d', '$.data[0].token', '15m')")?.source).toEqual({
      kind: 'response',
      request: 'Đăng nhập #1a2b3c4d',
      path: '$.data[0].token',
    });
  });

  it('strips the ID the picker adds to the name', () => {
    expect(plainName('Đăng nhập #1a2b3c4d')).toBe('Đăng nhập');
    expect(plainName('Đơn #12')).toBe('Đơn #12');
  });
});
