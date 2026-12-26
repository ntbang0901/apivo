import type { RunConfig } from '@/engine/api';

/** Bấm Chạy được ngay: mọi request, một vòng, theo môi trường đang bật. */
export const blankConfig = (change: Partial<RunConfig> = {}): RunConfig => ({
  name: '',
  items: [],
  skip: [],
  order: [],
  tags: [],
  skipTags: [],
  environment: null,
  iterations: null,
  data: '',
  delayMs: 0,
  stop: 'never',
  retryTimes: 0,
  retryWaitMs: 0,
  retryOnErrorStatus: false,
  timeoutMs: 0,
  threads: 1,
  together: [],
  togetherTags: [],
  cookies: 'shared',
  threadsShareCookies: false,
  keepVariables: true,
  bodies: 'all',
  ...change,
});

/** Nhiều hơn thế này thì chính máy gửi thành chỗ nghẽn. Phần ruột cũng dừng ở số này. */
export const MOST_THREADS = 100;
