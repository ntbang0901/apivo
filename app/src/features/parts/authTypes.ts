import type { AuthDoc } from '@/engine/api';
import { t } from '@/i18n';

type Text = () => string;
type Value = AuthDoc[string];

/** Nơi gửi một tham số tự thêm, tên như trong file. */
export type ExtraPlace = 'request_url' | 'request_body' | 'request_header';

export interface AuthParam {
  key: string;
  label: Text;
  /**
   * `secret` bị che và được nhắc cất vào kho; `code` là nhiều dòng; `extras` là bảng tham số tự thêm.
   */
  kind?: 'text' | 'secret' | 'secretCode' | 'code' | 'choice' | 'flag' | 'extras';
  choices?: readonly { value: string; label: Text; about?: Text }[];
  /** Những nơi gửi được của bảng `extras`, nơi thường dùng đứng đầu. */
  places?: readonly ExtraPlace[];
  /** Giá trị dùng khi người dùng chưa đặt, đúng như engine. */
  initial?: Value;
  hint?: Text;
  placeholder?: string;
  /** Hiện trong phần mở rộng, vì hầu hết mọi người không cần đụng tới. */
  advanced?: boolean | ((auth: AuthDoc) => boolean);
  shown?: (auth: AuthDoc) => boolean;
}

export interface AuthKind {
  type: string;
  name: Text;
  about: Text;
  params: AuthParam[];
  /** Giá trị đặt sẵn khi vừa chọn kiểu này, nhận những gì đang điền ở kiểu trước. */
  start?: (before: Partial<AuthDoc>) => Partial<AuthDoc>;
}

export const isAdvanced = ({ advanced = false }: AuthParam, auth: AuthDoc): boolean =>
  typeof advanced === 'function' ? advanced(auth) : advanced;

const same = (value: string) => ({ value, label: () => value });
export const sameAll = (...values: string[]) => values.map(same);
export const own = (auth: AuthDoc, key: string, initial: string) => String(auth[key] ?? initial);

export const username: AuthParam = { key: 'username', label: () => t('Tên đăng nhập') };
export const password: AuthParam = {
  key: 'password',
  label: () => t('Mật khẩu'),
  kind: 'secret',
};

/** Header hay query, với tên giá trị mà từng kiểu xác thực đang dùng. */
export const placeParam = (key: string, header: string, query: string): AuthParam => ({
  key,
  label: () => t('Đặt vào'),
  kind: 'choice',
  initial: header,
  choices: [
    { value: header, label: () => 'Header' },
    { value: query, label: () => t('Param của URL') },
  ],
});
