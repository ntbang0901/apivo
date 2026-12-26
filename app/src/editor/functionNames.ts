import type { VariableFunction } from '@/engine/api';
import { t } from '@/i18n';

/** Phần ruột chỉ biết tiếng Việt, nên lời giải thích của từng hàm được đặt lại ở đây theo tên. */
const ABOUT: Record<string, () => string> = {
  base64: () => t('Mã hóa Base64'),
  base64Url: () => t('Mã hóa Base64 dạng dùng trong URL, không có dấu ='),
  unbase64: () => t('Giải mã Base64'),
  hex: () => t('Viết dạng hex'),
  md5: () => t('Băm MD5'),
  sha1: () => t('Băm SHA-1'),
  sha256: () => t('Băm SHA-256'),
  sha512: () => t('Băm SHA-512'),
  hmacMd5: () => t('Ký HMAC-MD5 bằng một khóa'),
  hmacSha1: () => t('Ký HMAC-SHA1 bằng một khóa'),
  hmacSha256: () => t('Ký HMAC-SHA256 bằng một khóa'),
  hmacSha512: () => t('Ký HMAC-SHA512 bằng một khóa'),
  url: () => t('Mã hóa để đặt vào URL'),
  unurl: () => t('Giải mã chữ lấy từ URL'),
  json: () => t('Viết thành một chuỗi JSON, có cả dấu ngoặc kép'),
  upper: () => t('Đổi thành chữ hoa'),
  lower: () => t('Đổi thành chữ thường'),
  trim: () => t('Bỏ khoảng trắng ở hai đầu'),
  date: () => t('Viết thời điểm theo mẫu'),
};

export const aboutFunction = ({ name, about }: VariableFunction): string =>
  ABOUT[name]?.() ?? about;
