import type { ScanFinding } from '@/engine/api';
import { t } from '@/i18n';
import { partName } from '@/shell/partNames';

/** The kind of secret, in words users understand. */
export function kindOfSecret({ rule, label }: Pick<ScanFinding, 'rule' | 'label'>): string {
  switch (rule) {
    case 'field':
      return t('a value written in plain text');
    case 'known':
      return t('a value kept in a secret variable or the vault');
    case 'random':
      return t('a string that looks like a key');
    case 'private-key':
      return t('a private key');
    case 'jwt':
      return t('a JWT');
    case 'connection':
      return t('a password in a connection string');
    case 'url-password':
      return t('a password in the URL');
    case 'custom':
      return t('a value matching the pattern “{name}”', { name: label });
    default:
      return label;
  }
}

/** Mock code cannot read secret variables or the vault, so the app cannot store its value for it. */
export const isMockCode = ({ pointer }: Pick<ScanFinding, 'pointer'>): boolean =>
  /^\/(scenarios|helpers)\/\d+\/code$/.test(pointer);

/** Which field of the item, for example `Header Authorization`. */
export function placeOfSecret({ pointer, field }: Pick<ScanFinding, 'pointer' | 'field'>): string {
  const [, part = '', , inner] = pointer.split('/');
  const name = field;
  if (isMockCode({ pointer })) return t('Code');
  switch (part) {
    case 'headers':
      return name ? t('Header {name}', { name }) : t('Header');
    case 'params':
    case 'pathParams':
      return name ? t('Parameter {name}', { name }) : t('Parameter');
    case 'auth':
      return name ? t('Auth field {name}', { name }) : t('Auth field');
    case 'variables':
      return name ? t('Variable {name}', { name }) : t('Variables');
    case 'url':
      return t('URL');
    case 'savedBodies':
      return t('Saved body');
    case 'body':
      return name ? t('Body field {name}', { name }) : t('Body');
    case 'scripts':
      return t('Scripts');
    case 'checks':
      return t('Checks table');
    case 'examples':
      return t('Saved example');
    case 'message':
    case 'messages':
      return t('Message');
    case 'views':
      return inner === 'query' ? t('SQL query') : partName(part);
    case 'sources':
    case 'scenarios':
    case 'match':
    case 'address':
    case 'connection':
    case 'from':
      return partName(part);
    case 'settings':
      return pointer.startsWith('/settings/proxy/') ? t('Own proxy') : t('A field');
    case 'description':
      return t('Docs');
    case 'name':
      return t('Name');
    default:
      return t('A field');
  }
}
