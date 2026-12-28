import { describe, expect, it } from 'vitest';
import type { KeystoreTools, KeystoreView } from '@/engine/api';
import {
  blankDraft,
  configOf,
  credentialsOf,
  destination,
  draftOf,
  draftProblem,
  fieldPlace,
  freeStoreName,
  sendsPlain,
} from './draft';

const tools = (change: Partial<KeystoreTools> = {}): KeystoreTools => ({
  found: [],
  vaultTokenFile: false,
  awsProfiles: [],
  programs: true,
  ...change,
});

describe('bản nháp của kết nối', () => {
  it('chọn cách ít việc nhất theo những gì máy đang có', () => {
    expect(blankDraft('hashiCorp', 'Vault', tools()).method).toBe('oidc');
    expect(blankDraft('hashiCorp', 'Vault', tools({ vaultTokenFile: true })).method).toBe(
      'tokenFile',
    );
    expect(blankDraft('aws', 'AWS', tools()).keySource).toBe('typed');
    expect(blankDraft('command', 'Lệnh', tools({ found: ['pass'] })).line).toBe('pass show {name}');
  });

  it('đọc lại đúng cấu hình đang lưu', () => {
    const view = (config: KeystoreView['config']): KeystoreView => ({
      id: 'a',
      name: 'Kho',
      config,
      remember: false,
      filled: [],
      state: { type: 'signedOut' },
      step: null,
      signedIn: false,
      items: 0,
    });
    const configs: KeystoreView['config'][] = [
      {
        kind: 'hashiCorp',
        address: 'https://v:8200',
        namespace: 'a',
        skipVerify: true,
        auth: { method: 'password', engine: 'ldap', mount: 'x', username: 'an' },
      },
      {
        kind: 'aws',
        region: 'eu-west-1',
        keys: { source: 'typed', accessKeyId: 'AK' },
        mfaSerial: 'arn',
        roleArn: '',
        endpoint: '',
      },
      { kind: 'onePassword', signIn: 'serviceAccount', account: '' },
      { kind: 'command', line: 'pass show {name}', field: '' },
    ];
    for (const config of configs) {
      const draft = draftOf(view(config));
      expect(configOf(draft)).toEqual(config);
      expect(draft.remember).toBe(false);
    }
  });

  it('chỉ gửi những khóa mà cách đang chọn cần, và bỏ ô trống', () => {
    const draft = blankDraft('hashiCorp', 'Vault', null);
    const secrets = { token: 'hvs', password: 'cũ', secretId: '' };
    expect(credentialsOf({ ...draft, method: 'token', secrets })).toEqual({ token: 'hvs' });
    expect(credentialsOf({ ...draft, method: 'appRole', secrets })).toEqual({});
  });

  it('nói vì sao chưa lưu được, và tên mới không đụng tên cũ', () => {
    const draft = blankDraft('command', 'Lệnh', null);
    expect(draftProblem({ ...draft, line: 'echo' }, [])).toContain('{name}');
    expect(draftProblem({ ...draft, line: 'echo {name}' }, [])).toBeNull();
    expect(draftProblem({ ...draft, name: 'A' }, ['A'])).toBe(
      'A store with this name already exists',
    );
    expect(freeStoreName('AWS', ['AWS', 'AWS 2'])).toBe('AWS 3');
  });

  it('cảnh báo địa chỉ http ngoài máy này', () => {
    expect(sendsPlain('http://vault.congty.vn:8200')).toBe(true);
    expect(sendsPlain('http://127.0.0.1:8200')).toBe(false);
    expect(sendsPlain('http://localhost')).toBe(false);
    expect(sendsPlain('https://vault.congty.vn')).toBe(false);
  });

  it('nhận ra khi khóa đăng nhập sẽ được gửi tới máy khác', () => {
    const vault = { ...blankDraft('hashiCorp', 'Vault', null), address: 'https://v:8200/' };
    const at = (change: object) => destination(configOf({ ...vault, ...change }));
    expect(at({ namespace: 'is not' })).toBe('https://v:8200');
    expect(at({ address: 'https://khac:8200' })).not.toBe(at({}));
    const aws = blankDraft('aws', 'AWS', null);
    expect(destination(configOf({ ...aws, endpoint: 'http://localhost:4566/' }))).toBe(
      'http://localhost:4566',
    );
  });

  it('tên trường mở đầu bằng / viết như JSON pointer', () => {
    expect(fieldPlace('kv2:secret:app', 'mật khẩu#1')).toBe('kv2:secret:app#mật khẩu#1');
    expect(fieldPlace('kv2:kv:app', '/a~b/c')).toBe('kv2:kv:app#/~1a~0b~1c');
    expect(fieldPlace('kv2:secret:app', '')).toBe('kv2:secret:app#/');
  });
});
