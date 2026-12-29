export interface Assertion {
  /** The test writer's extra message, or the thing being asserted. */
  lead: string | null;
  expected: string;
  actual: string;
}

/** Words that can follow "to" in the message of an assertion. */
const CLAIM =
  /^ (to (?:not )?(?:be|have|equal|deeply|loosely|strictly|include|contain|match|exist|throw|satisfy|respond|increase|decrease|change|start|end)\b)/;
const RESULT = /^,? but (?:got|found) /;

/** This sentence lists errors rather than comparing two sides. */
const UNCLEAR = /^data to satisfy schema/;

/** Splits an assertion message into two sides. `null` when unsure of reading it right. */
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

/** Drops leading connecting words, so two sides stand next to each other for direct comparison. */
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
