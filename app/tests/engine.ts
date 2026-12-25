import type { Api, AppEvent, Envelope } from '@/engine/api';
import { connect } from '@/engine/client';
import { dispatch } from '@/state/events';

type Answers = {
  [M in keyof Api]?: (params: Api[M]['params']) => Api[M]['result'] | Promise<Api[M]['result']>;
};

export interface FakeEngine {
  /** Các lời gọi đã nhận, theo thứ tự. */
  calls: { method: string; params: unknown; workspace: string | null }[];
  paramsOf<M extends keyof Api>(method: M): Api[M]['params'][];
  /** Báo tin như phần ruột thật. */
  emit(event: AppEvent): void;
}

/** Phần ruột giả cho test giao diện. Phương thức không có câu trả lời thì trả về `null`. */
export function fakeEngine(answers: Answers = {}): FakeEngine {
  const calls: FakeEngine['calls'] = [];
  connect({
    async call(workspace, method, params) {
      calls.push({ method, params, workspace });
      const answer = answers[method as keyof Api] as ((params: unknown) => unknown) | undefined;
      return (await answer?.(params)) ?? null;
    },
    listen: () => () => {},
    blobUrl: (name) => `blob:${name}`,
  });
  return {
    calls,
    paramsOf: (method) =>
      calls.filter((one) => one.method === method).map(({ params }) => params) as never,
    emit: (event) => dispatch({ workspace: null, event } as Envelope, null),
  };
}
