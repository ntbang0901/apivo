import { t } from '@/i18n';

/** Số bit và có dấu hay không của từng kiểu số nguyên. Kiểu bọc của Google theo cùng luật. */
const INTEGERS: Record<string, [bits: number, signed: boolean]> = {
  int32: [32, true],
  sint32: [32, true],
  sfixed32: [32, true],
  uint32: [32, false],
  fixed32: [32, false],
  int64: [64, true],
  sint64: [64, true],
  sfixed64: [64, true],
  uint64: [64, false],
  fixed64: [64, false],
  'google.protobuf.Int32Value': [32, true],
  'google.protobuf.UInt32Value': [32, false],
  'google.protobuf.Int64Value': [64, true],
  'google.protobuf.UInt64Value': [64, false],
};

/** Số nguyên viết trong `text`, kể cả dạng `2.0` hay `1e3`. `null` khi có phần lẻ. */
function integerOf(text: string): bigint | null {
  if (/^-?\d+$/.test(text)) return BigInt(text);
  const value = Number(text);
  // Lớn hơn thì số thực không còn giữ được từng đơn vị, phần ruột cũng không nhận.
  return Number.isSafeInteger(value) ? BigInt(value) : null;
}

/** Vì sao `text` không làm được số của kiểu `type`, `null` khi được hay `type` không phải số nguyên. */
export function integerFlaw(text: string, type: string): string | null {
  const range = INTEGERS[type];
  if (!range) return null;
  const [bits, signed] = range;
  const value = integerOf(text);
  if (value === null) return t('Expected an integer ({type})', { type });
  const fits = signed
    ? BigInt.asIntN(bits, value) === value
    : BigInt.asUintN(bits, value) === value;
  return fits ? null : t('{value} is out of range for {type}', { value: text, type });
}

/** Khóa của map luôn viết thành chuỗi nhưng phải đọc được theo kiểu khóa trong .proto. */
export function keyFlaw(key: string, type: string): string | null {
  const fits =
    type === 'string' ||
    (type === 'bool' ? key === 'true' || key === 'false' : integerFlaw(key, type) === null);
  return fits ? null : t('Key “{key}” is not {type}', { key, type });
}

export const isByte = (text: string): boolean => {
  const value = integerOf(text);
  return value !== null && value >= 0n && value <= 255n;
};
