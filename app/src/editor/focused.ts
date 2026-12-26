/** Ô chữ mà người dùng đang hoặc vừa đứng trong đó, để lệnh và phím tắt làm việc với nó. */
export interface FocusedText {
  element: HTMLElement;
  /** Phần tử của cây hoặc bản nháp chứa ô này. */
  item: string | null;
  selected: () => string;
  /** Thay chữ đang chọn. Thiếu khi ô chỉ để đọc. */
  replace?: ((text: string) => void) | undefined;
  /** Chữ `{{biến}}` ở con trỏ. */
  variable: () => HTMLElement | null;
  openCard: (place: HTMLElement) => void;
}

let current: FocusedText | null = null;

export const focusText = (text: FocusedText): void => {
  current = text;
};

/** Bảng lệnh lấy con trỏ đi, nên ô vẫn được nhớ cho tới khi nó biến mất hoặc ô khác được chọn. */
export const focusedText = (): FocusedText | null =>
  current?.element.isConnected && current.element.checkVisibility?.() !== false ? current : null;
