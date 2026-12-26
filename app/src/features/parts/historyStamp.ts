import { create } from 'zustand';

/** Tăng khi có chuyện làm lịch sử thay đổi cũ đi mà file không đổi, ví dụ vừa commit. */
export const useHistoryStamp = create<{ at: number }>(() => ({ at: 0 }));

export const historyMoved = (): void => useHistoryStamp.setState(({ at }) => ({ at: at + 1 }));
