import type { Config } from '@/engine/api';
import { t } from '@/i18n';

export type StoreKind = Config['kind'];

export const KINDS: StoreKind[] = ['hashiCorp', 'aws', 'onePassword', 'command'];

export const kindName = (kind: StoreKind): string =>
  ({
    hashiCorp: 'HashiCorp Vault',
    aws: 'AWS',
    onePassword: '1Password',
    command: t('External command'),
  })[kind];

export const kindAbout = (kind: StoreKind): string =>
  ({
    hashiCorp: t('KV 1, KV 2 and dynamic secrets. Works with OpenBao too.'),
    aws: t('Secrets Manager and Parameter Store.'),
    onePassword: t(
      'Through the op command, with the 1Password app on this machine or a service account.',
    ),
    command: t('macOS Keychain, pass, Doppler, Infisical, bws or a command you write.'),
  })[kind];

export interface Template {
  label: string;
  /** The program must be present on the machine. */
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

/** An example place, written the way each store writes it. */
export const placeExample = (kind: StoreKind): string =>
  ({
    hashiCorp: 'secret/app/prod#password',
    aws: 'app/prod#password',
    onePassword: 'op://Vault/Item/password',
    command: 'ten-muc-trong-kho',
  })[kind];
