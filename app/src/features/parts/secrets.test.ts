import { expect, test } from 'vitest';
import { soundsSecret } from './secrets';

test('recognizes secret names however they are written', () => {
  for (const name of ['api_key', 'apiKey', 'ACCESS-TOKEN', 'mật khẩu', 'client.secret']) {
    expect(soundsSecret(name), name).toBe(true);
  }
  for (const name of ['base_url', 'keyword', 'khóa học', 'mã đơn']) {
    expect(soundsSecret(name), name).toBe(false);
  }
});
