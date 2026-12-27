import type { HopResponse, HopView, SendReport, TestView } from '@/engine/api';

/** Các mẩu của một lần gửi, đủ mọi trường, để test chỉ viết phần nó quan tâm. */
export const hopResponse = (extra: Partial<HopResponse> = {}): HopResponse => ({
  status: 200,
  reason: 'OK',
  version: 'HTTP/1.1',
  headers: [],
  headerBytes: 0,
  bodyBytes: 0,
  body: { text: '', masked: null, bytes: 0, truncated: false },
  ...extra,
});

export const hop = (extra: Partial<HopView> = {}): HopView => ({
  method: 'GET',
  url: 'https://a.test/x',
  maskedUrl: null,
  version: 'HTTP/1.1',
  headers: [],
  headerBytes: 0,
  bodyBytes: 0,
  body: { text: '', masked: null, bytes: 0, truncated: false },
  response: hopResponse(),
  timings: {
    startedAt: 0,
    dns: 1,
    tcp: 2,
    tls: 3,
    send: 1,
    wait: 10,
    download: 3,
    total: 20,
  },
  connection: null,
  refusedCookies: [],
  ...extra,
});

export const sendReport = (extra: Partial<SendReport> = {}): SendReport => ({
  id: 'lần 1',
  history: null,
  at: 0,
  state: 'answered',
  error: null,
  grpc: null,
  response: {
    status: 200,
    reason: 'OK',
    version: 'HTTP/1.1',
    headers: [],
    trailers: [],
    mime: 'application/json',
    language: 'json',
    size: 5,
    headerBytes: 100,
    bodyBytes: 5,
    decodeError: null,
    cut: null,
  },
  hops: [hop()],
  tests: [],
  scriptErrors: [],
  warnings: [],
  missingVariables: [],
  visualizer: null,
  barred: [],
  lockedScript: false,
  elapsed: 20,
  ...extra,
});

export const testView = (extra: Partial<TestView> = {}): TestView => ({
  check: false,
  row: null,
  name: 'Trả về 200',
  state: 'passed',
  message: null,
  phase: 'afterResponse',
  owner: 'Xem',
  ownerId: 'xem',
  line: null,
  ...extra,
});
