import { useDoc } from '@/state/docs';
import { useSends } from '@/state/send';
import { isStreaming, useCalls } from '../calls';
import { methodsOf, useDefinitions } from '../definitions';

/** Kiểu của lời gọi đang hiện: của kết quả, không thì của method đang chọn. */
function useKind(id: string) {
  const report = useSends((state) => state.reports[id]?.grpc?.kind);
  const method = useDoc<'grpc'>(id)?.method;
  const chosen = useDefinitions((all) =>
    methodsOf(all[id]?.view).find((one) => one.path === method),
  );
  return report ?? chosen?.kind ?? null;
}

/**
 * Danh sách tin có ích khi server gửi nhiều, và khi app đang gửi nhiều. Client gửi nhiều xong rồi
 * thì chỉ còn một tin trả về, đọc ở mục Phản hồi.
 */
export function useStreamShown(id: string): boolean {
  const kind = useKind(id);
  const report = useSends((state) => state.reports[id]?.id);
  const isRunning = useCalls((state) => id in state.running);
  const hasLog = useCalls(
    (state) => id in state.running || (report !== undefined && report in state.logs),
  );
  if (!hasLog) return false;
  return kind === 'serverStream' || kind === 'bidi' || (isRunning && isStreaming(kind));
}

/** Có kết quả để xem body, metadata và trailer. */
export function useAnswered(id: string): boolean {
  return useSends((state) => state.reports[id] !== undefined);
}
