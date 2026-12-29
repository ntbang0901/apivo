import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import { t } from '@/i18n';
import { type Documented, known } from './jsdoc/functions';
import { describeFunction } from './jsdoc/view';

interface Entry {
  name: string;
  /** The function's parameters. Missing means a property. */
  args?: string;
  about?: () => string;
}

const scope = (what: () => string): Entry[] => [
  {
    name: 'get',
    args: 'name',
    about: () => t('Value of a variable in {scope}', { scope: what() }),
  },
  {
    name: 'set',
    args: 'name, value',
    about: () => t('Set a variable in {scope}', { scope: what() }),
  },
  { name: 'has', args: 'name', about: () => t('Whether the variable exists') },
  { name: 'unset', args: 'name', about: () => t('Delete a variable') },
  { name: 'clear', args: '', about: () => t('Delete all variables') },
  { name: 'replaceIn', args: 'text', about: () => t('Replace {{variables}} in a piece of text') },
  { name: 'toObject', args: '', about: () => t('All variables as an object') },
];

const list = (item: () => string): Entry[] => [
  { name: 'get', args: 'name', about: () => t('Value of a {item}', { item: item() }) },
  { name: 'has', args: 'name', about: () => t('Whether a {item} exists', { item: item() }) },
  { name: 'add', args: '{ key, value }', about: () => t('Add a {item}', { item: item() }) },
  {
    name: 'upsert',
    args: '{ key, value }',
    about: () => t('Add or replace a {item}', { item: item() }),
  },
  { name: 'remove', args: 'name', about: () => t('Remove a {item}', { item: item() }) },
  {
    name: 'each',
    args: 'item => {}',
    about: () => t('Run a function for each {item}', { item: item() }),
  },
  { name: 'toObject', args: '', about: () => t('All of them as an object') },
  { name: 'count', args: '', about: () => t('Count') },
];

const header = () => t('header');
const cookie = () => t('cookie');

const words = (...names: string[]): Entry[] => names.map((name) => ({ name }));

/** Chai's chain words and common assertions. */
const ASSERTIONS: Entry[] = [
  { name: 'equal', args: 'value', about: () => t('Equal, compared like ===') },
  { name: 'eql', args: 'value', about: () => t('Same content') },
  { name: 'include', args: 'value', about: () => t('Contains') },
  { name: 'match', args: '/regex/', about: () => t('Matches an expression') },
  { name: 'property', args: 'name, value', about: () => t('Has a property') },
  { name: 'lengthOf', args: 'count', about: () => t('Has exactly this many items') },
  { name: 'above', args: 'number', about: () => t('Greater than') },
  { name: 'below', args: 'number', about: () => t('Less than') },
  { name: 'within', args: 'low, high', about: () => t('Within a range') },
  { name: 'oneOf', args: '[a, b]', about: () => t('Is one of the values') },
  { name: 'a', args: "'string'", about: () => t('Has the right data type') },
  { name: 'keys', args: "'a', 'b'", about: () => t('Has exactly these keys') },
  { name: 'members', args: '[a, b]', about: () => t('Has exactly these items') },
  { name: 'satisfy', args: 'value => true', about: () => t('Satisfies a function') },
  ...words('ok', 'true', 'false', 'null', 'undefined', 'empty', 'exist'),
  ...words('to', 'be', 'have', 'not', 'and', 'deep', 'any', 'all', 'that', 'is', 'an', 'at'),
];

const RESPONSE_STATES = words(
  'ok',
  'success',
  'info',
  'redirection',
  'clientError',
  'serverError',
  'error',
  'accepted',
  'badRequest',
  'unauthorized',
  'forbidden',
  'notFound',
  'rateLimited',
  'withBody',
  'json',
);

const RESPONSE_CHECKS: Entry[] = [
  { name: 'status', args: '200', about: () => t('Status code, or its name') },
  { name: 'header', args: 'name, value', about: () => t('Has a header') },
  { name: 'body', args: 'text', about: () => t('Body equals, or matches an expression') },
  { name: 'jsonBody', args: 'path, value', about: () => t('JSON has a value at a path') },
  { name: 'jsonSchema', args: 'schema', about: () => t('JSON matches a schema') },
  { name: 'responseTime', about: () => t('Time, to compare further with below or above') },
  { name: 'responseSize', args: 'bytes', about: () => t('Size in bytes') },
];

const API: Record<string, Entry[]> = {
  '': [
    { name: 'pm', about: () => t('Everything about the request, the response and variables') },
    { name: 'console', about: () => t('Print to the console') },
    { name: 'require', args: "'lodash'", about: () => t('Use a bundled library') },
    { name: 'CryptoJS', about: () => t('Hashing and encryption') },
    { name: 'setTimeout', args: '() => {}, ms' },
    { name: 'setInterval', args: '() => {}, ms' },
    { name: 'atob', args: 'text' },
    { name: 'btoa', args: 'text' },
    ...words('URL', 'URLSearchParams', 'TextEncoder', 'TextDecoder', 'crypto', 'Buffer'),
  ],
  console: ['log', 'info', 'warn', 'error', 'debug'].map((name) => ({ name, args: 'value' })),
  pm: [
    {
      name: 'test',
      args: "'name', () => {}",
      about: () => t('One test, shown under Test results'),
    },
    { name: 'expect', args: 'value', about: () => t('Check a value') },
    {
      name: 'response',
      about: () => t('The response just received. Only available after sending'),
    },
    { name: 'request', about: () => t('The request about to be sent, or just sent') },
    { name: 'environment', about: () => t('Variables of the active environment') },
    { name: 'collectionVariables', about: () => t('Collection variables') },
    { name: 'globals', about: () => t('Globals') },
    { name: 'variables', about: () => t('All variables, in priority order') },
    { name: 'iterationData', about: () => t('The data row of this iteration') },
    { name: 'cookies', about: () => t('Cookies of this address') },
    { name: 'vault', about: () => t('Secret vault') },
    { name: 'datasets', args: "'name'", about: () => t('Query a dataset with SQL') },
    { name: 'info', about: () => t('Request name and iteration count') },
    {
      name: 'sendRequest',
      args: 'request, (error, response) => {}',
      about: () => t('Send another request'),
    },
    { name: 'execution', about: () => t('Control the run') },
    { name: 'visualizer', about: () => t('Render the response with your own template') },
    { name: 'require', args: "'lodash'", about: () => t('Use a bundled library') },
  ],
  'pm.environment': scope(() => t('the environment')),
  'pm.collectionVariables': scope(() => t('the collection')),
  'pm.globals': scope(() => t('globals')),
  'pm.variables': scope(() => t('this send')),
  'pm.iterationData': scope(() => t('the data row')).filter(({ name }) => !/set|clear/.test(name)),
  'pm.vault': [
    { name: 'get', args: 'name', about: () => t('Read a secret, returns a Promise') },
    { name: 'set', args: 'name, value', about: () => t('Store a secret, returns a Promise') },
    { name: 'unset', args: 'name', about: () => t('Delete a secret, returns a Promise') },
  ],
  'pm.info': [
    { name: 'eventName', about: () => t('prerequest or test') },
    { name: 'iteration', about: () => t('Current iteration, starting at 0') },
    { name: 'iterationCount', about: () => t('Total iterations') },
    { name: 'requestName', about: () => t('Request name') },
    { name: 'requestId', about: () => t('Request ID') },
  ],
  'pm.request': [
    { name: 'url', about: () => t('URL') },
    { name: 'method', about: () => t('Method') },
    { name: 'headers', about: () => t('The headers') },
    { name: 'body', about: () => t('The content to send') },
    {
      name: 'addHeader',
      args: '{ key, value }',
      about: () => t('Add a {item}', { item: header() }),
    },
    { name: 'removeHeader', args: 'name', about: () => t('Remove a {item}', { item: header() }) },
    {
      name: 'upsertHeader',
      args: '{ key, value }',
      about: () => t('Add or replace a {item}', { item: header() }),
    },
    { name: 'addQueryParams', args: "'a=1&b=2'", about: () => t('Add a param to the URL') },
    { name: 'removeQueryParams', args: "['a']", about: () => t('Remove a param from the URL') },
  ],
  'pm.request.url': [
    { name: 'toString', args: '' },
    { name: 'getHost', args: '' },
    { name: 'getPath', args: '' },
    { name: 'getPathWithQuery', args: '' },
    { name: 'getQueryString', args: '' },
    { name: 'query', about: () => t("The URL's params") },
  ],
  'pm.request.url.query': list(() => t('param')),
  'pm.request.headers': list(header),
  'pm.request.body': [
    { name: 'mode' },
    { name: 'raw' },
    { name: 'urlencoded' },
    { name: 'formdata' },
    { name: 'update', args: 'body', about: () => t('Replace the whole body') },
  ],
  'pm.response': [
    { name: 'code', about: () => t('Status code') },
    { name: 'status', about: () => t('Status text') },
    { name: 'json', args: '', about: () => t('Body parsed as JSON') },
    { name: 'text', args: '', about: () => t('Body as text') },
    { name: 'headers', about: () => t('The headers') },
    { name: 'responseTime', about: () => t('Milliseconds') },
    { name: 'responseSize', about: () => t('Size in bytes') },
    { name: 'cookies', about: () => t('Cookies set by the response') },
    { name: 'reason', args: '' },
    { name: 'to', about: () => t('Check the response') },
  ],
  'pm.response.headers': list(header),
  'pm.response.cookies': list(cookie),
  'pm.response.to': words('have', 'be', 'not'),
  'pm.response.to.have': RESPONSE_CHECKS,
  'pm.response.to.be': RESPONSE_STATES,
  'pm.response.to.not': words('have', 'be'),
  'pm.response.to.not.have': RESPONSE_CHECKS,
  'pm.response.to.not.be': RESPONSE_STATES,
  'pm.cookies': [
    ...list(cookie),
    { name: 'jar', args: '', about: () => t('Cookie jar for every address') },
  ],
  'pm.execution': [
    {
      name: 'setNextRequest',
      args: 'name',
      about: () => t('The next request to run, null to stop'),
    },
    { name: 'skipRequest', args: '', about: () => t("Don't send this request") },
    { name: 'runRequest', args: 'id', about: () => t('Run another request in the collection') },
    { name: 'location', about: () => t('Path to the running request') },
  ],
  'pm.visualizer': [
    { name: 'set', args: 'template, data', about: () => t('Handlebars template and data') },
    { name: 'clear', args: '' },
  ],
};

/** Mock code only has these, unlike request scripts. */
const MOCK: Record<string, Entry[]> = {
  '': [
    { name: 'req', about: () => t('The incoming call') },
    { name: 'res', about: () => t('The response being written') },
    { name: 'pm', about: () => t('State, saved examples and variables') },
    {
      name: 'require',
      args: "'./lib/rest'",
      about: () => t('Use a file next to the mock or a built-in library'),
    },
    { name: 'http', about: () => t("Like Node's http module") },
    { name: 'console', about: () => t('Write to the mock log') },
    { name: 'setTimeout', args: '() => {}, ms' },
    ...words('URL', 'URLSearchParams', 'Buffer', 'crypto', 'process'),
  ],
  console: ['log', 'info', 'warn', 'error'].map((name) => ({ name, args: 'value' })),
  http: [{ name: 'createServer', args: '(req, res) => {}' }, { name: 'STATUS_CODES' }],
  req: [
    { name: 'method', about: () => t('Method') },
    { name: 'url', about: () => t('Path with query') },
    { name: 'headers', about: () => t('Headers, lower-case names') },
    { name: 'rawHeaders' },
    { name: 'query', about: () => t('Query parsed into an object') },
    { name: 'body', about: () => t('Body parsed by Content-Type') },
    { name: 'text', args: '', about: () => t('Body as text') },
    { name: 'on', args: "'data', (chunk) => {}" },
    { name: 'once', args: "'end', () => {}" },
  ],
  res: [
    { name: 'statusCode', about: () => t('Status code') },
    { name: 'setHeader', args: 'name, value' },
    { name: 'getHeader', args: 'name' },
    { name: 'removeHeader', args: 'name' },
    { name: 'writeHead', args: 'status, headers' },
    { name: 'write', args: 'chunk', about: () => t('Send part of the body now') },
    { name: 'end', args: 'body', about: () => t('Send the last part and finish') },
    { name: 'headersSent' },
    { name: 'writableEnded' },
  ],
  pm: [
    { name: 'state', about: () => t('Data kept between calls') },
    { name: 'mock', about: () => t('Match and answer with saved examples') },
    { name: 'datasets', args: "'name'", about: () => t('Query a dataset with SQL') },
    { name: 'variables', about: () => t('Read-only variables') },
    { name: 'environment', about: () => t("Variables of the mock's environment") },
    { name: 'collectionVariables', about: () => t('Collection variables') },
    { name: 'globals', about: () => t('Globals') },
    { name: 'test', args: "'name', () => {}", about: () => t('A check, written to the log') },
    { name: 'expect', args: 'value', about: () => t('Check a value') },
  ],
  'pm.mock': [
    {
      name: 'matchRequest',
      args: "'Name #id', req",
      about: () => t('Whether the call matches a saved request'),
    },
    {
      name: 'sendExample',
      args: "'Name #id/Example', res",
      about: () => t('Answer with a saved example'),
    },
  ],
  'pm.state': [
    { name: 'get', args: 'key', about: () => t('Read, returns a Promise') },
    { name: 'set', args: 'key, value', about: () => t('Write, returns a Promise') },
    { name: 'delete', args: 'key' },
    { name: 'has', args: 'key' },
    { name: 'keys', args: '' },
    { name: 'size', args: '' },
    { name: 'clear', args: '' },
    { name: 'toObject', args: '' },
    { name: 'increment', args: 'key, 1', about: () => t('Add to a number') },
    { name: 'push', args: 'key, item', about: () => t('Append to an array') },
    { name: 'addToSet', args: 'key, item', about: () => t('Add to an array if missing') },
  ],
};

function toCompletion({ name, args, about }: Entry): Completion {
  return {
    label: name,
    type: args === undefined ? 'property' : 'function',
    ...(args === undefined ? {} : { detail: `(${args})` }),
    ...(about ? { info: about() } : {}),
  };
}

/** Suggestions for what is right under `prefix`, taken from the functions the script declares. */
function ownCompletions(functions: Documented[], prefix: string): Completion[] {
  const found = new Map<string, Completion>();
  for (const one of functions) {
    if (!one.name.startsWith(prefix)) continue;
    const [label = '', ...deeper] = one.name.slice(prefix.length).split('.');
    if (deeper.length) {
      if (!found.has(label)) found.set(label, { label, type: 'variable' });
      continue;
    }
    found.set(label, {
      label,
      type: 'function',
      detail: `(${one.params.join(', ')})`,
      ...(one.doc || one.from ? { info: () => describeFunction(one) } : {}),
    });
  }
  return [...found.values()];
}

const completionOf =
  (api: Record<string, Entry[]>, afterCall: Entry[]) =>
  async (context: CompletionContext): Promise<CompletionResult | null> => {
    const chain = context.matchBefore(/[\w$]+(?:\.[\w$]*)+$/);
    const call = context.matchBefore(/\)(?:\s*\.[\w$]*)+$/);
    const found = call ?? chain;
    if (!found) {
      const word = context.matchBefore(/[\w$]+$/);
      if (!word && !context.explicit) return null;
      const { localCompletionSource } = await import('@codemirror/lang-javascript');
      const local = localCompletionSource(context)?.options ?? [];
      const own = ownCompletions(known(context.state), '');
      const taken = new Set(own.map(({ label }) => label));
      const options = [
        ...(api[''] ?? []).map(toCompletion),
        ...own,
        ...local.filter(({ label }) => !taken.has(label)),
      ];
      return { from: word?.from ?? context.pos, options, validFor: /^[\w$]*$/ };
    }
    const dot = found.text.lastIndexOf('.');
    const prefix = found.text.slice(0, dot);
    const options = call
      ? afterCall.map(toCompletion)
      : (api[prefix]?.map(toCompletion) ?? ownCompletions(known(context.state), `${prefix}.`));
    if (!options.length) return null;
    return { from: found.from + dot + 1, options, validFor: /^[\w$]*$/ };
  };

/** Suggests `pm.*`, assertions after `pm.expect(…)`, and the script's functions and variable names. */
export const scriptCompletion = completionOf(API, ASSERTIONS);

/**
 * Suggestions for mock code: `req`, `res`, `pm.mock`, `pm.state`, and the file's functions and variable
 * names.
 */
export const mockCompletion = completionOf(MOCK, []);
