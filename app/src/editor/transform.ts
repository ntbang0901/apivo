import { splitTemplate } from './template';

const bytes = (text: string) => new TextEncoder().encode(text);

/** Transforms plain text and keeps `{{variables}}` as they are, since their values are not known. */
const aroundVariables = (text: string, change: (part: string) => string): string =>
  splitTemplate(text)
    .map((piece) => (piece.name === undefined ? change(piece.text) : piece.text))
    .join('');

/** The whole stretch is exactly one variable, so it is transformed by a function run at send time. */
const alone = (text: string, call: string): string | null => {
  const [first, second] = splitTemplate(text);
  return first?.name !== undefined && !second ? `{{${first.name.trim()} | ${call}}}` : null;
};

export function encodeUrl(text: string): string {
  return (
    alone(text, 'url') ??
    aroundVariables(text, (part) =>
      // Half of a surrogate pair makes `encodeURIComponent` throw.
      encodeURIComponent(part.toWellFormed?.() ?? part),
    )
  );
}

/** `null` when the text is not an encoded URL, or decoding gives the same text. */
export function decodeUrl(text: string): string | null {
  try {
    const decoded = decodeURIComponent(text);
    return decoded === text ? null : decoded;
  } catch {
    return null;
  }
}

/** `null` when the stretch mixes variables and text: without the values Base64 cannot be computed. */
export function encodeBase64(text: string): string | null {
  const whole = alone(text, 'base64');
  if (whole) return whole;
  if (splitTemplate(text).some(({ name }) => name !== undefined)) return null;
  return btoa(Array.from(bytes(text), (byte) => String.fromCharCode(byte)).join(''));
}

/** Accepts the URL-safe variant and missing `=`. `null` when no text comes out. */
export function decodeBase64(text: string): string | null {
  const plain = text.replace(/\s+/g, '').replace(/-/g, '+').replace(/_/g, '/').replace(/=+$/, '');
  if (!plain || plain.length % 4 === 1 || /[^A-Za-z0-9+/]/.test(plain)) return null;
  try {
    const raw = Uint8Array.from(atob(plain), (letter) => letter.charCodeAt(0));
    return new TextDecoder('utf-8', { fatal: true }).decode(raw);
  } catch {
    return null;
  }
}

export interface Jwt {
  header: Record<string, unknown>;
  payload: Record<string, unknown>;
}

/** Reads the header and payload of a JWT. The signature is not verified. */
export function readJwt(text: string): Jwt | null {
  const parts = text
    .trim()
    .replace(/^Bearer\s+/i, '')
    .split('.');
  if (parts.length !== 3) return null;
  const [header, payload] = parts.map((part) => object(decodeBase64(part)));
  return header && payload ? { header, payload } : null;
}

function object(text: string | null | undefined): Record<string, unknown> | null {
  if (!text) return null;
  try {
    const value: unknown = JSON.parse(text, exactly);
    return value && typeof value === 'object' && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
}

/** A number too long for JavaScript shows digit for digit as in the token. */
function exactly(_: string, value: unknown, context?: { source?: string }): unknown {
  const isRounded = typeof value === 'number' && Math.abs(value) > Number.MAX_SAFE_INTEGER;
  return isRounded && context?.source ? context.source : value;
}
