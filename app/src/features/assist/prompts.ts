import type { TurnLimits } from '@/engine/api';

export interface Ask {
  prompt: string;
  limits: TurnLimits;
}

/**
 * Names come from collections and servers. Cut, kept on one line and quoted, so that a name cannot
 * pose as part of the message.
 */
export const quoted = (text: string): string =>
  JSON.stringify(text.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]+/gu, ' ').slice(0, 200));

const READING = ['workspace', 'guide', 'find', 'read', 'variables', 'list_results', 'read_result'];
const may = (sends: number, ...tools: string[]): TurnLimits => ({
  sends,
  tools: [...READING, ...tools],
});
const fixing = (sends: number) => may(sends, 'edit', 'send_request', 'undo');

const request = (name: string, id: string) => `the request ${quoted(name)} (ID ${quoted(id)})`;

export const success = (name: string, id: string): Ask => ({
  prompt: `Get a successful response from ${request(name, id)}. Send it, read the error, fix one cause at a time and send again until the status is 2xx. If a secret is missing, ask me to fill the variable; do not invent one. Do not change the address or the method to get around the error. You may send at most 6 times; when they run out, tell me what you tried.`,
  limits: may(6, 'edit', 'set_variables', 'send_request', 'undo'),
});

export const visualize = (name: string, id: string): Ask => ({
  prompt: `Visualize the response of ${request(name, id)}. Read the real response first (the attached send, or send once if there is none). Write pm.visualizer.set in its post-response script, keeping what the script already does, then run the script on that response again with the rerun of send_request to check it. Read guide "visualizer".`,
  limits: fixing(1),
});

export const tests = (name: string, id: string): Ask => ({
  prompt: `Write tests for ${request(name, id)}. Read its response and examples, then check the status, types, required fields and data rules in its post-response script, keeping what is there. Run them on the response again until they pass. If a test fails because the API is wrong, leave it failing and tell me.`,
  limits: fixing(3),
});

export const debug = (name: string, id: string): Ask => ({
  prompt: `Debug ${request(name, id)}. Read the request as it was sent, the response, the console and the send before it. State the cause with the evidence, then propose the fix before applying it.`,
  limits: fixing(2),
});

export const explore = (name: string, id: string): Ask => ({
  prompt: `Explore what the API around ${request(name, id)} can do. Read its collection, and the linked specification if there is one (compare_spec). Summarize what the API offers and suggest the next three requests to try. Change nothing.`,
  limits: { ...may(10, 'compare_spec', 'send_request'), safeOnly: true },
});

/** More names than this make a message nobody reads. */
const NAMED = 10;

export function failedTests(name: string, id: string, failed: string[]): Ask {
  const listed = failed.slice(0, NAMED).map(quoted).join(', ');
  const more = failed.length > NAMED ? ` and ${failed.length - NAMED} more` : '';
  return {
    prompt: `These tests of ${request(name, id)} failed: ${listed}${more}. Read the response and the script, and say whether the API or the test is wrong. Change a test only if the test is wrong.`,
    limits: fixing(2),
  };
}

export const runFailure = (run: number, row: number, name: string): Ask => ({
  prompt: `In the collection run "run:${run}", the request ${quoted(name)} (item "${row}") failed. Read it with read_result, find the cause and say what to fix.`,
  limits: fixing(3),
});

export const runFailures = (run: number): Ask => ({
  prompt: `Some requests failed in the collection run "run:${run}". Read the failures with read_result, group them by cause and say what to fix.`,
  limits: fixing(3),
});

export const conflict = (question: string, name: string): Ask => ({
  prompt: `Two people changed ${quoted(name)} in different ways. Read the sync conflict with read_result, id ${quoted(`conflict:${question}`)}. Explain the difference and say which version you would keep. I will make the choice myself.`,
  limits: may(0),
});

export const decision = (
  collection: string,
  comparison: string,
  change: number,
  name: string,
): Ask => ({
  prompt: `The specification and I both changed ${quoted(name)}. Use compare_spec with collection ${quoted(collection)}, comparison ${quoted(comparison)} and item ${change}. Explain both values and say which one you would keep. Do not apply anything.`,
  limits: may(1, 'compare_spec'),
});
