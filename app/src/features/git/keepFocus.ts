import { type FocusEventHandler, type RefObject, useEffect, useRef } from 'react';

interface Kept {
  ref: RefObject<HTMLDivElement | null>;
  tabIndex: number;
  onFocus: FocusEventHandler;
  onBlur: FocusEventHandler;
}

/**
 * Nút vừa bấm có thể biến mất cùng việc nó làm xong. Khi đó con trỏ phải ở lại khung này, không thì
 * người dùng bàn phím bị đưa về đầu trang.
 */
export function useKeptFocus(): Kept {
  const ref = useRef<HTMLDivElement>(null);
  const isInside = useRef(false);
  useEffect(() => {
    if (isInside.current && document.activeElement === document.body) ref.current?.focus();
  });
  return {
    ref,
    tabIndex: -1,
    onFocus: () => {
      isInside.current = true;
    },
    // Phần tử bị gỡ khỏi trang thì không có sự kiện này, còn nút bị tắt trong lúc chạy thì có.
    onBlur: ({ target }) => {
      isInside.current = target instanceof HTMLButtonElement && target.disabled;
    },
  };
}
