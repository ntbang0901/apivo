export interface Assertion {
  /** Lời người viết test đặt thêm, hoặc thứ đang được kiểm tra. */
  lead: string | null;
  expected: string;
  actual: string;
}

/** Những chữ có thể đứng ngay sau "to" trong câu báo của các phép so sánh. */
const CLAIM =
  /^ (to (?:not )?(?:be|have|equal|deeply|loosely|strictly|include|contain|match|exist|throw|satisfy|respond|increase|decrease|change|start|end)\b)/;
const RESULT = /^,? but (?:got|found) /;

/** Câu đầu liệt kê các lỗi chứ không so hai vế, câu sau của phần ruột đặt ngược hai con số. */
const UNCLEAR = /^(?:data to satisfy schema|response size to equal)/;

/** Tách câu báo của một phép so sánh thành hai vế. `null` khi không chắc đọc đúng. */
export function readAssertion(message: string): Assertion | null {
  const [head, comment] = /^(?:([\s\S]*?): )?expected /.exec(message) ?? [];
  if (head === undefined || comment === 'Error') return null;
  const body = message.slice(head.length);
  if (UNCLEAR.test(body)) return null;
  const claimAt = indexOutsideQuotes(body, CLAIM);
  if (claimAt === null) return null;
  const subject = body.slice(0, claimAt);
  const rest = body.slice(claimAt + 1);
  const resultAt = indexOutsideQuotes(rest, RESULT);
  if (resultAt === null) {
    return { lead: comment ?? null, expected: tidy(rest), actual: subject };
  }
  const lead = [comment, subject === 'response' ? undefined : subject].filter(Boolean).join(': ');
  return {
    lead: lead || null,
    expected: tidy(rest.slice(0, resultAt)),
    actual: rest.slice(resultAt).replace(RESULT, ''),
  };
}

/** Bỏ những chữ nối ở đầu, để hai vế đứng cạnh nhau thì so được ngay. */
const tidy = (claim: string) =>
  claim.replace(/^to (?:(?:be|have) |(?:deeply |loosely |strictly )?equal )/, '');

function indexOutsideQuotes(text: string, wanted: RegExp): number | null {
  let quote = '';
  for (let at = 0; at < text.length; at++) {
    const char = text.charAt(at);
    if (quote) {
      if (char === '\\') at++;
      else if (char === quote) quote = '';
    } else if (char === "'" || char === '"') {
      quote = char;
    } else if ((char === ' ' || char === ',') && wanted.test(text.slice(at, at + 40))) {
      return at;
    }
  }
  return null;
}
