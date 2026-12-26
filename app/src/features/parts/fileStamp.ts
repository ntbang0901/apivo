import { create } from 'zustand';

/** Tăng khi app vừa ghi một file mà không chắc là của phần tử nào, nên không có sự kiện nào báo. */
export const useFileStamp = create<{ at: number }>(() => ({ at: 0 }));

export const fileWritten = (): void => useFileStamp.setState(({ at }) => ({ at: at + 1 }));
