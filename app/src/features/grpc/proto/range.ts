import { t } from '@/i18n';

/** Bit width and signedness of each integer type. Google's wrapper types follow the same rules. */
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

/** The integer written in `text`, including forms like `2.0` or `1e3`. `null` when it has a fraction. */
function integerOf(text: string): bigint | null {
  if (/^-?\d+$/.test(text)) return BigInt(text);
  const value = Number(text);
  // Beyond this a float no longer keeps each unit, and the engine rejects it too.
  return Number.isSafeInteger(value) ? BigInt(value) : null;
}

/** Why `text` cannot be a number of `type`, `null` when it can or `type` is not an integer. */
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

/** Map keys are always written as strings but must read as the .proto key type. */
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
