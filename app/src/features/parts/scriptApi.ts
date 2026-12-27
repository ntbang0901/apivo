import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import { t } from '@/i18n';
import { type Documented, known } from './jsdoc/functions';
import { describeFunction } from './jsdoc/view';

interface Entry {
  name: string;
  /** Tham số của hàm. Thiếu nghĩa là thuộc tính. */
  args?: string;
  about?: () => string;
}

const scope = (what: () => string): Entry[] => [
  {
    name: 'get',
    args: 'name',
    about: () => t('Giá trị của biến trong {scope}', { scope: what() }),
  },
  { name: 'set', args: 'name, value', about: () => t('Đặt biến trong {scope}', { scope: what() }) },
  { name: 'has', args: 'name', about: () => t('Có biến này không') },
  { name: 'unset', args: 'name', about: () => t('Xóa biến') },
  { name: 'clear', args: '', about: () => t('Xóa mọi biến') },
  { name: 'replaceIn', args: 'text', about: () => t('Thay {{biến}} trong một đoạn chữ') },
  { name: 'toObject', args: '', about: () => t('Mọi biến dưới dạng object') },
];

const list = (item: () => string): Entry[] => [
  { name: 'get', args: 'name', about: () => t('Giá trị của {item}', { item: item() }) },
  { name: 'has', args: 'name', about: () => t('Có {item} này không', { item: item() }) },
  { name: 'add', args: '{ key, value }', about: () => t('Thêm {item}', { item: item() }) },
  {
    name: 'upsert',
    args: '{ key, value }',
    about: () => t('Thêm hoặc thay {item}', { item: item() }),
  },
  { name: 'remove', args: 'name', about: () => t('Bỏ {item}', { item: item() }) },
  {
    name: 'each',
    args: 'item => {}',
    about: () => t('Chạy một hàm với từng {item}', { item: item() }),
  },
  { name: 'toObject', args: '', about: () => t('Tất cả dưới dạng object') },
  { name: 'count', args: '', about: () => t('Số lượng') },
];

const header = () => t('header');
const cookie = () => t('cookie');

const words = (...names: string[]): Entry[] => names.map((name) => ({ name }));

/** Các từ nối của Chai và những phép so sánh hay dùng. */
const ASSERTIONS: Entry[] = [
  { name: 'equal', args: 'value', about: () => t('Bằng, so sánh như ===') },
  { name: 'eql', args: 'value', about: () => t('Giống hệt về nội dung') },
  { name: 'include', args: 'value', about: () => t('Có chứa') },
  { name: 'match', args: '/regex/', about: () => t('Khớp biểu thức') },
  { name: 'property', args: 'name, value', about: () => t('Có thuộc tính') },
  { name: 'lengthOf', args: 'count', about: () => t('Có đúng số phần tử') },
  { name: 'above', args: 'number', about: () => t('Lớn hơn') },
  { name: 'below', args: 'number', about: () => t('Nhỏ hơn') },
  { name: 'within', args: 'low, high', about: () => t('Nằm trong khoảng') },
  { name: 'oneOf', args: '[a, b]', about: () => t('Là một trong các giá trị') },
  { name: 'a', args: "'string'", about: () => t('Đúng kiểu dữ liệu') },
  { name: 'keys', args: "'a', 'b'", about: () => t('Có đúng các khóa') },
  { name: 'members', args: '[a, b]', about: () => t('Có đúng các phần tử') },
  { name: 'satisfy', args: 'value => true', about: () => t('Thỏa một hàm') },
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
  { name: 'status', args: '200', about: () => t('Mã trạng thái, hoặc tên của mã') },
  { name: 'header', args: 'name, value', about: () => t('Có header') },
  { name: 'body', args: 'text', about: () => t('Body đúng bằng, hoặc khớp biểu thức') },
  { name: 'jsonBody', args: 'path, value', about: () => t('JSON có giá trị ở một đường dẫn') },
  { name: 'jsonSchema', args: 'schema', about: () => t('JSON đúng với schema') },
  { name: 'responseTime', about: () => t('Thời gian, để so tiếp bằng below hoặc above') },
  { name: 'responseSize', args: 'bytes', about: () => t('Số byte') },
];

const API: Record<string, Entry[]> = {
  '': [
    { name: 'pm', about: () => t('Mọi thứ về request, response và biến') },
    { name: 'console', about: () => t('Ghi ra bảng điều khiển') },
    { name: 'require', args: "'lodash'", about: () => t('Dùng một thư viện có sẵn') },
    { name: 'CryptoJS', about: () => t('Băm và mã hóa') },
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
      about: () => t('Một phép kiểm tra, hiện ở mục Kết quả test'),
    },
    { name: 'expect', args: 'value', about: () => t('So sánh một giá trị') },
    { name: 'response', about: () => t('Response vừa nhận. Chỉ có sau khi gửi') },
    { name: 'request', about: () => t('Request sắp gửi hoặc vừa gửi') },
    { name: 'environment', about: () => t('Biến của môi trường đang chọn') },
    { name: 'collectionVariables', about: () => t('Biến của collection') },
    { name: 'globals', about: () => t('Biến toàn cục') },
    { name: 'variables', about: () => t('Mọi biến, theo thứ tự ưu tiên') },
    { name: 'iterationData', about: () => t('Dòng dữ liệu của vòng chạy này') },
    { name: 'cookies', about: () => t('Cookie của địa chỉ này') },
    { name: 'vault', about: () => t('Kho bí mật') },
    { name: 'datasets', args: "'name'", about: () => t('Hỏi một dataset bằng SQL') },
    { name: 'info', about: () => t('Tên request và số vòng chạy') },
    {
      name: 'sendRequest',
      args: 'request, (error, response) => {}',
      about: () => t('Gửi thêm một request'),
    },
    { name: 'execution', about: () => t('Điều khiển lần chạy') },
    { name: 'visualizer', about: () => t('Vẽ response theo mẫu của bạn') },
    { name: 'require', args: "'lodash'", about: () => t('Dùng một thư viện có sẵn') },
  ],
  'pm.environment': scope(() => t('môi trường')),
  'pm.collectionVariables': scope(() => t('collection')),
  'pm.globals': scope(() => t('biến toàn cục')),
  'pm.variables': scope(() => t('lần gửi này')),
  'pm.iterationData': scope(() => t('dòng dữ liệu')).filter(({ name }) => !/set|clear/.test(name)),
  'pm.vault': [
    { name: 'get', args: 'name', about: () => t('Đọc một bí mật, trả về Promise') },
    { name: 'set', args: 'name, value', about: () => t('Cất một bí mật, trả về Promise') },
    { name: 'unset', args: 'name', about: () => t('Xóa một bí mật, trả về Promise') },
  ],
  'pm.info': [
    { name: 'eventName', about: () => t('prerequest hoặc test') },
    { name: 'iteration', about: () => t('Vòng đang chạy, tính từ 0') },
    { name: 'iterationCount', about: () => t('Tổng số vòng') },
    { name: 'requestName', about: () => t('Tên request') },
    { name: 'requestId', about: () => t('ID của request') },
  ],
  'pm.request': [
    { name: 'url', about: () => t('Địa chỉ') },
    { name: 'method', about: () => t('Method') },
    { name: 'headers', about: () => t('Các header') },
    { name: 'body', about: () => t('Nội dung gửi đi') },
    {
      name: 'addHeader',
      args: '{ key, value }',
      about: () => t('Thêm {item}', { item: header() }),
    },
    { name: 'removeHeader', args: 'name', about: () => t('Bỏ {item}', { item: header() }) },
    {
      name: 'upsertHeader',
      args: '{ key, value }',
      about: () => t('Thêm hoặc thay {item}', { item: header() }),
    },
    { name: 'addQueryParams', args: "'a=1&b=2'", about: () => t('Thêm param vào URL') },
    { name: 'removeQueryParams', args: "['a']", about: () => t('Bỏ param khỏi URL') },
  ],
  'pm.request.url': [
    { name: 'toString', args: '' },
    { name: 'getHost', args: '' },
    { name: 'getPath', args: '' },
    { name: 'getPathWithQuery', args: '' },
    { name: 'getQueryString', args: '' },
    { name: 'query', about: () => t('Các param của URL') },
  ],
  'pm.request.url.query': list(() => t('param')),
  'pm.request.headers': list(header),
  'pm.request.body': [
    { name: 'mode' },
    { name: 'raw' },
    { name: 'urlencoded' },
    { name: 'formdata' },
    { name: 'update', args: 'body', about: () => t('Thay cả body') },
  ],
  'pm.response': [
    { name: 'code', about: () => t('Mã trạng thái') },
    { name: 'status', about: () => t('Tên của mã trạng thái') },
    { name: 'json', args: '', about: () => t('Body đã đọc thành JSON') },
    { name: 'text', args: '', about: () => t('Body dưới dạng chữ') },
    { name: 'headers', about: () => t('Các header') },
    { name: 'responseTime', about: () => t('Mili giây') },
    { name: 'responseSize', about: () => t('Số byte') },
    { name: 'cookies', about: () => t('Cookie mà response đặt') },
    { name: 'reason', args: '' },
    { name: 'to', about: () => t('Kiểm tra response') },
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
    { name: 'jar', args: '', about: () => t('Kho cookie của mọi địa chỉ') },
  ],
  'pm.execution': [
    {
      name: 'setNextRequest',
      args: 'name',
      about: () => t('Request chạy tiếp theo, null là dừng'),
    },
    { name: 'skipRequest', args: '', about: () => t('Không gửi request này') },
    { name: 'runRequest', args: 'id', about: () => t('Chạy một request khác trong collection') },
    { name: 'location', about: () => t('Đường dẫn tới request đang chạy') },
  ],
  'pm.visualizer': [
    { name: 'set', args: 'template, data', about: () => t('Mẫu Handlebars và dữ liệu') },
    { name: 'clear', args: '' },
  ],
};

/** Code của mock chỉ có những thứ này, khác script của request. */
const MOCK: Record<string, Entry[]> = {
  '': [
    { name: 'req', about: () => t('Lời gọi đang tới') },
    { name: 'res', about: () => t('Câu trả lời đang viết') },
    { name: 'pm', about: () => t('State, ví dụ đã lưu và biến') },
    {
      name: 'require',
      args: "'./lib/rest'",
      about: () => t('Dùng file cạnh mock hay thư viện có sẵn'),
    },
    { name: 'http', about: () => t('Như module http của Node') },
    { name: 'console', about: () => t('Ghi ra log của mock') },
    { name: 'setTimeout', args: '() => {}, ms' },
    ...words('URL', 'URLSearchParams', 'Buffer', 'crypto', 'process'),
  ],
  console: ['log', 'info', 'warn', 'error'].map((name) => ({ name, args: 'value' })),
  http: [{ name: 'createServer', args: '(req, res) => {}' }, { name: 'STATUS_CODES' }],
  req: [
    { name: 'method', about: () => t('Method') },
    { name: 'url', about: () => t('Đường dẫn kèm query') },
    { name: 'headers', about: () => t('Header, tên viết thường') },
    { name: 'rawHeaders' },
    { name: 'query', about: () => t('Query đã đọc thành object') },
    { name: 'body', about: () => t('Body đã đọc theo Content-Type') },
    { name: 'text', args: '', about: () => t('Body dưới dạng chữ') },
    { name: 'on', args: "'data', (chunk) => {}" },
    { name: 'once', args: "'end', () => {}" },
  ],
  res: [
    { name: 'statusCode', about: () => t('Mã trạng thái') },
    { name: 'setHeader', args: 'name, value' },
    { name: 'getHeader', args: 'name' },
    { name: 'removeHeader', args: 'name' },
    { name: 'writeHead', args: 'status, headers' },
    { name: 'write', args: 'chunk', about: () => t('Gửi đi ngay một phần body') },
    { name: 'end', args: 'body', about: () => t('Gửi phần cuối và kết thúc') },
    { name: 'headersSent' },
    { name: 'writableEnded' },
  ],
  pm: [
    { name: 'state', about: () => t('Dữ liệu giữ giữa các lần gọi') },
    { name: 'mock', about: () => t('So và trả theo ví dụ đã lưu') },
    { name: 'datasets', args: "'name'", about: () => t('Hỏi một dataset bằng SQL') },
    { name: 'variables', about: () => t('Biến chỉ đọc') },
    { name: 'environment', about: () => t('Biến của môi trường mock đã chọn') },
    { name: 'collectionVariables', about: () => t('Biến của collection') },
    { name: 'globals', about: () => t('Biến toàn cục') },
    { name: 'test', args: "'name', () => {}", about: () => t('Phép kiểm tra, ghi vào log') },
    { name: 'expect', args: 'value', about: () => t('So sánh một giá trị') },
  ],
  'pm.mock': [
    {
      name: 'matchRequest',
      args: "'Name #id', req",
      about: () => t('Lời gọi có khớp request đã lưu không'),
    },
    {
      name: 'sendExample',
      args: "'Name #id/Example', res",
      about: () => t('Trả một ví dụ đã lưu'),
    },
  ],
  'pm.state': [
    { name: 'get', args: 'key', about: () => t('Đọc, trả về Promise') },
    { name: 'set', args: 'key, value', about: () => t('Ghi, trả về Promise') },
    { name: 'delete', args: 'key' },
    { name: 'has', args: 'key' },
    { name: 'keys', args: '' },
    { name: 'size', args: '' },
    { name: 'clear', args: '' },
    { name: 'toObject', args: '' },
    { name: 'increment', args: 'key, 1', about: () => t('Cộng vào một số') },
    { name: 'push', args: 'key, item', about: () => t('Thêm vào cuối mảng') },
    { name: 'addToSet', args: 'key, item', about: () => t('Thêm vào mảng nếu chưa có') },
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

/** Gợi ý cho những gì nằm ngay dưới `prefix`, lấy từ hàm mà script khai. */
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

/** Gợi ý `pm.*`, các phép so sánh sau `pm.expect(…)`, hàm và tên biến của script. */
export const scriptCompletion = completionOf(API, ASSERTIONS);

/** Gợi ý cho code của mock: `req`, `res`, `pm.mock`, `pm.state`, hàm và tên biến trong file. */
export const mockCompletion = completionOf(MOCK, []);
