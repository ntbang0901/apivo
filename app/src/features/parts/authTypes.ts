import type { AuthDoc } from '@/engine/api';
import { t } from '@/i18n';

type Text = () => string;
type Value = AuthDoc[string];

/** Where to send an added parameter, named as in the file. */
export type ExtraPlace = 'request_url' | 'request_body' | 'request_header';

export interface AuthParam {
  key: string;
  label: Text;
  /**
   * `secret` is masked and suggests the vault; `code` is multiline; `extras` is the table of added
   * parameters.
   */
  kind?: 'text' | 'secret' | 'secretCode' | 'code' | 'choice' | 'flag' | 'extras';
  choices?: readonly { value: string; label: Text; about?: Text }[];
  /** Where the `extras` table can send to, the usual place first. */
  places?: readonly ExtraPlace[];
  /** The value used when the user set none, exactly as the engine does. */
  initial?: Value;
  hint?: Text;
  placeholder?: string;
  /** Shown in the advanced part, since most people never touch it. */
  advanced?: boolean | ((auth: AuthDoc) => boolean);
  shown?: (auth: AuthDoc) => boolean;
}

export interface AuthKind {
  type: string;
  name: Text;
  about: Text;
  params: AuthParam[];
  /** The values preset when this type is chosen, taking what was filled in the previous type. */
  start?: (before: Partial<AuthDoc>) => Partial<AuthDoc>;
}

export const isAdvanced = ({ advanced = false }: AuthParam, auth: AuthDoc): boolean =>
  typeof advanced === 'function' ? advanced(auth) : advanced;

const same = (value: string) => ({ value, label: () => value });
export const sameAll = (...values: string[]) => values.map(same);
export const own = (auth: AuthDoc, key: string, initial: string) => String(auth[key] ?? initial);

export const username: AuthParam = { key: 'username', label: () => t('Username') };
export const password: AuthParam = {
  key: 'password',
  label: () => t('Password'),
  kind: 'secret',
};

/** Header or query, with the value name each authorization type uses. */
export const placeParam = (key: string, header: string, query: string): AuthParam => ({
  key,
  label: () => t('Add to'),
  kind: 'choice',
  initial: header,
  choices: [
    { value: header, label: () => 'Header' },
    { value: query, label: () => t('URL param') },
  ],
});
