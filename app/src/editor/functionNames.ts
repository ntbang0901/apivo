import type { VariableFunction } from '@/engine/api';
import { t } from '@/i18n';

/** Phần ruột chỉ biết tiếng Việt, nên lời giải thích của từng hàm được đặt lại ở đây theo tên. */
const ABOUT: Record<string, () => string> = {
  base64: () => t('Base64-encode'),
  base64Url: () => t('Base64-encode for URLs, without ='),
  unbase64: () => t('Base64-decode'),
  hex: () => t('Write as hex'),
  md5: () => t('MD5 hash'),
  sha1: () => t('SHA-1 hash'),
  sha256: () => t('SHA-256 hash'),
  sha512: () => t('SHA-512 hash'),
  hmacMd5: () => t('Sign with HMAC-MD5 and a key'),
  hmacSha1: () => t('Sign with HMAC-SHA1 and a key'),
  hmacSha256: () => t('Sign with HMAC-SHA256 and a key'),
  hmacSha512: () => t('Sign with HMAC-SHA512 and a key'),
  url: () => t('Encode for use in a URL'),
  unurl: () => t('Decode text taken from a URL'),
  json: () => t('Write as a JSON string, quotes included'),
  upper: () => t('Uppercase'),
  lower: () => t('Lowercase'),
  trim: () => t('Trim spaces at both ends'),
  date: () => t('Format a date and time'),
};

export const aboutFunction = ({ name, about }: VariableFunction): string =>
  ABOUT[name]?.() ?? about;
