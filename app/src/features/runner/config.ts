import type { RunConfig } from '@/engine/api';

/** Ready to run: every request, one iteration, with the active environment. */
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
  rows: null,
  beyond: 'last',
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
  mocks: [],
  ...change,
});

/** The longest pause between two sends is one hour. */
export const LONGEST_WAIT = 3_600_000;

/** Beyond this the sending machine itself becomes the bottleneck. The engine stops here too. */
export const MOST_THREADS = 100;
