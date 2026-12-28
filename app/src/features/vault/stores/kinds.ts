import type { Config } from '@/engine/api';
import { t } from '@/i18n';

export type StoreKind = Config['kind'];

export const KINDS: StoreKind[] = ['hashiCorp', 'aws', 'onePassword', 'command'];

export const kindName = (kind: StoreKind): string =>
  ({
    hashiCorp: 'HashiCorp Vault',
    aws: 'AWS',
    onePassword: '1Password',
    command: t('Lệnh ngoài'),
  })[kind];

export const kindAbout = (kind: StoreKind): string =>
  ({
    hashiCorp: t('KV 1, KV 2 và secret động. Dùng được cả với OpenBao.'),
    aws: t('Secrets Manager và Parameter Store.'),
    onePassword: t('Qua lệnh op, với app 1Password trên máy hoặc service account.'),
    command: t('Keychain của macOS, pass, Doppler, Infisical, bws hoặc lệnh bạn tự viết.'),
  })[kind];

export interface Template {
  label: string;
  /** Chương trình phải có trên máy. */
  tool: string;
  line: string;
  field: string;
}

export const TEMPLATES: Template[] = [
  {
    label: 'Keychain (macOS)',
    tool: 'security',
    line: 'security find-generic-password -s {name} -w',
    field: '',
  },
  { label: 'pass', tool: 'pass', line: 'pass show {name}', field: '' },
  { label: 'Doppler', tool: 'doppler', line: 'doppler secrets get {name} --plain', field: '' },
  {
    label: 'Infisical',
    tool: 'infisical',
    line: 'infisical secrets get {name} --plain',
    field: '',
  },
  { label: 'bws', tool: 'bws', line: 'bws secret get {name} --output json', field: 'value' },
];

/** Ví dụ về chỗ lấy, đúng kiểu viết của từng kho. */
export const placeExample = (kind: StoreKind): string =>
  ({
    hashiCorp: 'secret/app/prod#password',
    aws: 'app/prod#password',
    onePassword: 'op://Vault/Item/password',
    command: 'ten-muc-trong-kho',
  })[kind];
