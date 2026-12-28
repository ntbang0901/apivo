import type { Config, KeystoreTools, KeystoreView, PasswordKind } from '@/engine/api';
import { t } from '@/i18n';
import { type StoreKind, TEMPLATES } from './kinds';

export type VaultMethod = 'oidc' | 'token' | 'tokenFile' | 'appRole' | 'password' | 'jwt';

/** Mọi ô của hộp nối kho. Ô của loại khác thì bỏ qua, nên đổi qua đổi lại không mất chữ đã gõ. */
export interface Draft {
  kind: StoreKind;
  name: string;
  remember: boolean;
  address: string;
  namespace: string;
  skipVerify: boolean;
  method: VaultMethod;
  mount: string;
  role: string;
  redirect: string;
  roleId: string;
  engine: PasswordKind;
  username: string;
  issuer: string;
  clientId: string;
  scope: string;
  region: string;
  keySource: 'profile' | 'typed';
  profile: string;
  accessKeyId: string;
  mfaSerial: string;
  roleArn: string;
  endpoint: string;
  signIn: 'app' | 'serviceAccount';
  account: string;
  line: string;
  field: string;
  /** Khóa đăng nhập vừa gõ, theo tên mà phần ruột dùng. Ô trống là giữ khóa đang có. */
  secrets: Record<string, string>;
}

/** Tên chưa kho nào dùng. */
export function freeStoreName(base: string, taken: string[]): string {
  if (!taken.includes(base)) return base;
  for (let count = 2; ; count++) {
    const name = `${base} ${count}`;
    if (!taken.includes(name)) return name;
  }
}

const EMPTY: Omit<Draft, 'kind' | 'name' | 'method' | 'keySource' | 'line' | 'field'> = {
  remember: true,
  address: '',
  namespace: '',
  skipVerify: false,
  mount: '',
  role: '',
  redirect: '',
  roleId: '',
  engine: 'userpass',
  username: '',
  issuer: '',
  clientId: '',
  scope: '',
  region: '',
  profile: '',
  accessKeyId: '',
  mfaSerial: '',
  roleArn: '',
  endpoint: '',
  signIn: 'app',
  account: '',
  secrets: {},
};

/** Bản nháp của một kết nối mới, với cách ít việc nhất theo những gì máy đang có. */
export function blankDraft(kind: StoreKind, name: string, tools: KeystoreTools | null): Draft {
  const template = TEMPLATES.find(({ tool }) => tools?.found.includes(tool));
  return {
    ...EMPTY,
    kind,
    name,
    method: tools?.vaultTokenFile ? 'tokenFile' : 'oidc',
    keySource: tools && tools.awsProfiles.length === 0 ? 'typed' : 'profile',
    profile: tools?.awsProfiles[0]?.name ?? '',
    line: template?.line ?? '',
    field: template?.field ?? '',
  };
}

export function draftOf({ name, config, remember }: KeystoreView): Draft {
  const base = { ...blankDraft(config.kind, name, null), remember };
  switch (config.kind) {
    case 'hashiCorp': {
      const { address, namespace, skipVerify, auth } = config;
      const own = { ...base, address, namespace, skipVerify };
      if (auth.method === 'token') {
        return { ...own, method: auth.fromFile ? 'tokenFile' : 'token' };
      }
      const { method, ...fields } = auth;
      return { ...own, ...fields, method };
    }
    case 'aws': {
      const { keys, region, mfaSerial, roleArn, endpoint } = config;
      const source =
        keys.source === 'profile'
          ? { keySource: keys.source, profile: keys.profile }
          : { keySource: keys.source, accessKeyId: keys.accessKeyId };
      return { ...base, ...source, region, mfaSerial, roleArn, endpoint };
    }
    case 'onePassword':
      return { ...base, signIn: config.signIn, account: config.account };
    case 'command':
      return { ...base, line: config.line, field: config.field };
  }
}

export function configOf(draft: Draft): Config {
  switch (draft.kind) {
    case 'hashiCorp': {
      const { address, namespace, skipVerify, method, mount, role, redirect } = draft;
      const auth = {
        oidc: { method: 'oidc' as const, mount, role, redirect },
        token: { method: 'token' as const, fromFile: false },
        tokenFile: { method: 'token' as const, fromFile: true },
        appRole: { method: 'appRole' as const, mount, roleId: draft.roleId },
        password: {
          method: 'password' as const,
          engine: draft.engine,
          mount,
          username: draft.username,
        },
        jwt: {
          method: 'jwt' as const,
          issuer: draft.issuer,
          clientId: draft.clientId,
          scope: draft.scope,
          mount,
          role,
          redirect,
        },
      }[method];
      return { kind: 'hashiCorp', address: address.trim(), namespace, skipVerify, auth };
    }
    case 'aws': {
      const { region, mfaSerial, roleArn, endpoint } = draft;
      const keys =
        draft.keySource === 'profile'
          ? { source: 'profile' as const, profile: draft.profile }
          : { source: 'typed' as const, accessKeyId: draft.accessKeyId.trim() };
      return { kind: 'aws', region: region.trim(), keys, mfaSerial, roleArn, endpoint };
    }
    case 'onePassword':
      return { kind: 'onePassword', signIn: draft.signIn, account: draft.account.trim() };
    case 'command':
      return { kind: 'command', line: draft.line.trim(), field: draft.field.trim() };
  }
}

/** Nơi khóa đăng nhập được gửi tới. Đổi nơi này thì phần ruột bỏ khóa đang cất. */
export function destination(config: Config): string {
  switch (config.kind) {
    case 'hashiCorp':
      return config.address.trim().replace(/\/+$/, '');
    case 'aws':
      return config.endpoint.trim().replace(/\/+$/, '');
    case 'onePassword':
      return config.account.trim();
    case 'command':
      return config.line;
  }
}

/** Những khóa đăng nhập mà cách đang chọn cần tới. */
export function secretNames(draft: Draft): string[] {
  switch (draft.kind) {
    case 'hashiCorp':
      return {
        oidc: [],
        jwt: [],
        tokenFile: [],
        token: ['token'],
        appRole: ['secretId'],
        password: ['password'],
      }[draft.method];
    case 'aws':
      return draft.keySource === 'typed' ? ['secretAccessKey', 'sessionToken'] : [];
    case 'onePassword':
      return draft.signIn === 'serviceAccount' ? ['serviceAccountToken'] : [];
    case 'command':
      return [];
  }
}

export function credentialsOf(draft: Draft): Record<string, string> {
  const wanted = secretNames(draft);
  return Object.fromEntries(
    Object.entries(draft.secrets).filter(([name, value]) => wanted.includes(name) && value),
  );
}

/** Kho có phiên đăng nhập để nhớ. */
export const hasSession = (draft: Draft): boolean =>
  draft.kind === 'hashiCorp'
    ? !['token', 'tokenFile'].includes(draft.method)
    : draft.kind === 'aws';

/** Vì sao chưa lưu được, hoặc `null`. */
export function draftProblem(draft: Draft, taken: string[]): string | null {
  const name = draft.name.trim();
  if (!name) return t('The store has no name yet');
  if (name.includes('"')) return t('A store name can\'t contain "');
  if (taken.includes(name)) return t('A store with this name already exists');
  if (draft.kind === 'hashiCorp') {
    if (!draft.address.trim()) return t('The URL is missing');
    if (draft.method === 'appRole' && !draft.roleId.trim()) return t('The Role ID is missing');
    if (draft.method === 'password' && !draft.username.trim()) {
      return t('The username is missing');
    }
    if (draft.method === 'jwt' && !(draft.issuer.trim() && draft.clientId.trim())) {
      return t('The issuer and Client ID are missing');
    }
  }
  if (draft.kind === 'aws' && draft.keySource === 'typed' && !draft.accessKeyId.trim()) {
    return t('The access key ID is missing');
  }
  if (draft.kind === 'command' && !draft.line.includes('{name}')) {
    return t('The command line needs a {place} slot for the name of the item', { place: '{name}' });
  }
  return null;
}

/** `http://` ra ngoài máy này thì token đi không mã hóa. */
export function sendsPlain(address: string): boolean {
  const host = /^http:\/\/([^/:]+|\[[^\]]+\])/i.exec(address.trim())?.[1];
  return host !== undefined && !/^(localhost|127(\.\d+){3}|\[::1\])$/i.test(host);
}

/** Một trường của secret. Tên rỗng hay mở đầu bằng `/` phải viết như JSON pointer mới đọc lại được. */
export function fieldPlace(place: string, field: string): string {
  const pointer = `/${field.replaceAll('~', '~0').replaceAll('/', '~1')}`;
  return `${place}#${field === '' || field.startsWith('/') ? pointer : field}`;
}
