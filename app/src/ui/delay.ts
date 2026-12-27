import { useEffect, useRef, useState } from 'react';

/** Việc xong trong chừng này ms thì người dùng không thấy gì. */
export const BEFORE = 200;
/** Thứ báo đang chờ đã hiện thì đứng ít nhất chừng này ms, để không nháy. */
export const AT_LEAST = 300;

/**
 * `true` khi `busy` đã kéo dài quá `before`, và từ đó giữ ít nhất `hold` ms. Cho thứ nằm chồng lên nội
 * dung. Nội dung thật tới thì vẽ ngay, không đợi thứ này tắt.
 */
export function useBusy(busy: boolean, hold = AT_LEAST, before = BEFORE): boolean {
  const [shown, setShown] = useState(false);
  const since = useRef(0);
  useEffect(() => {
    if (busy === shown) return;
    const wait = busy ? before : Math.max(0, since.current + hold - Date.now());
    const timer = setTimeout(() => {
      since.current = Date.now();
      setShown(busy);
    }, wait);
    return () => clearTimeout(timer);
  }, [busy, shown, hold, before]);
  return shown;
}

/**
 * Như `useBusy` nhưng xong là tắt ngay, cho nút bấm và cho thứ đứng thế chỗ nội dung: giữ lại là mời bấm
 * một việc đã xong, hoặc che mất thứ vừa tới.
 */
export function useSlow(busy: boolean): boolean {
  return useBusy(busy, 0) && busy;
}
