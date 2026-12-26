import { useEffect, useRef, useState } from 'react';

/**
 * Số đang gõ chỉ có tác dụng khi gõ xong, cho những cài đặt mà số nhỏ đi là xóa mất dữ liệu. Muốn đổi
 * 1000 thành 500 thì phải đi qua số 5, mà một lần gửi lúc đó là xóa gần hết lịch sử.
 */
export function useTypedNumber(saved: number, save: (value: number) => void) {
  const [typed, setTyped] = useState<number | null | undefined>();
  const done = () => {
    if (typeof typed === 'number' && typed !== saved) save(typed);
    setTyped(undefined);
  };
  const last = useRef(done);
  useEffect(() => {
    last.current = done;
  });
  // Đóng tab bằng phím tắt thì ô mất đi mà không kịp báo là đã rời ô.
  useEffect(() => () => last.current(), []);
  return { value: typed === undefined ? saved : typed, onChange: setTyped, onDone: done };
}
