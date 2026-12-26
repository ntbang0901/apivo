import { create } from 'zustand';
import { useSends } from '@/state/send';

/**
 * Kết quả đang hiện trong một tab nhưng là lần gửi của request khác: tab mở lại từ lịch sử của một bản
 * nháp đã đóng. Khóa là ID của kết quả, nên gửi lần mới trong tab đó thì tự thôi.
 */
const useOwners = create<Record<string, string>>(() => ({}));

export function setOwner(report: string, item: string): void {
  useOwners.setState({ [report]: item });
}

/** Request mà các lần gửi của nó là lần trước, lần sau của kết quả đang hiện trong tab `id`. */
export function ownerOf(id: string): string {
  const report = useSends.getState().reports[id];
  return (report && useOwners.getState()[report.id]) ?? id;
}

export function useOwner(id: string): string {
  const report = useSends((state) => state.reports[id]?.id ?? '');
  return useOwners((owners) => owners[report]) ?? id;
}
