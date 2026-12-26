import { describe, expect, it } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { blankBody, blankField, blankPart, blankRequest } from '@/state/blank';
import { socket } from '../../../tests/kinds';
import { usedNames } from './used';

describe('tên biến mà một request dùng', () => {
  it('lấy theo thứ tự gặp, mỗi tên một lần', () => {
    const request = blankRequest({
      url: '{{host}}/users/:id',
      params: [blankField({ name: 'page', value: '{{page}}' })],
      pathParams: [blankField({ name: 'id', value: '{{user}}' })],
      headers: [blankField({ name: 'X-{{header}}', value: '{{host}}' })],
      auth: { type: 'bearer', token: '{{token}}' },
    });
    expect(usedNames(request)).toEqual(['host', 'page', 'user', 'header', 'token']);
  });

  it('WebSocket: cả biến trong tin đang soạn', () => {
    const doc = socket({
      url: 'wss://{{host}}/gia',
      message: { type: 'json', text: '{"ma": "{{ma}}"}' },
    });
    expect(usedNames(doc)).toEqual(['host', 'ma']);
  });

  it('bỏ qua dòng đã tắt và biến có sẵn', () => {
    const request = blankRequest({
      url: 'https://a.test/{{$guid}}',
      headers: [blankField({ name: 'A', value: '{{off}}', enabled: false })],
    });
    expect(usedNames(request)).toEqual([]);
  });

  it('chỉ xem phần body đang được gửi', () => {
    const body = {
      ...blankBody(),
      text: '{"a": {{raw}}}',
      form: [blankField({ name: 'a', value: '{{form}}' })],
      parts: [
        blankPart({ name: 'a', value: '{{part}}' }),
        blankPart({ name: 'b', type: 'file', files: ['{{folder}}/b.txt'] }),
      ],
      file: '{{file}}',
      query: '{ user(id: "{{gql}}") }',
      variables: '{"id": "{{id}}"}',
    };
    const names = (type: typeof body.type) => usedNames(blankRequest({ body: { ...body, type } }));
    expect(names('none')).toEqual([]);
    expect(names('json')).toEqual(['raw']);
    expect(names('form')).toEqual(['form']);
    expect(names('multipart')).toEqual(['part', 'folder']);
    expect(names('file')).toEqual(['file']);
    expect(names('graphql')).toEqual(['gql', 'id']);
  });

  it('lấy tên biến bên trong hàm, còn câu hỏi lúc gửi thì không phải là biến', () => {
    const url =
      "{{host}}/{{ mã | hmacSha256(khóa, 'x') | hex }}?otp={{?Mã OTP}}&f={{$file('a.txt')}}";
    expect(usedNames(blankRequest({ url }))).toEqual(['host', 'mã', 'khóa']);
  });

  it('đi tiếp vào giá trị của biến, kể cả khi chúng nhắc tới nhau', () => {
    const variable = (name: string, value: string): VisibleVariable => ({
      name,
      value,
      secret: false,
      origin: 'globals',
      scope: 'globals',
      scopeName: '',
      shadowed: false,
      fromVault: null,
      empty: false,
    });
    const variables = [variable('host', '{{cổng}}{{nhánh}}'), variable('cổng', '{{host}}')];
    expect(usedNames(blankRequest({ url: '{{host}}' }), null, variables)).toEqual([
      'host',
      'cổng',
      'nhánh',
    ]);
  });

  it('tính cả header và xác thực nhận từ cấp trên', () => {
    const extra = [
      [blankField({ name: 'A', value: '{{shared}}' })],
      { type: 'basic', user: '{{me}}' },
    ];
    expect(usedNames(blankRequest({ url: '{{host}}' }), extra)).toEqual(['host', 'shared', 'me']);
  });
});
