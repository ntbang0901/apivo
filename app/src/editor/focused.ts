/** Ô chữ mà người dùng đang hoặc vừa đứng trong đó, để menu, lệnh và phím tắt làm việc với nó. */
export interface FocusedText {
  element: HTMLElement;
  /** Phần tử của cây hoặc bản nháp chứa ô này. */
  item: string | null;
  selected: () => string;
  /** Thay chữ đang chọn. Thiếu khi ô chỉ để đọc. */
  replace?: ((text: string) => void) | undefined;
  /**
   * Đổi chữ đang chọn thành chỗ dùng biến. Trả về `false` khi chữ đang chọn không đổi được như vậy.
   * Thiếu khi ô này không dùng được biến.
   */
  use?: ((name: string) => boolean) | undefined;
  /** Tên nên đặt cho giá trị đang chọn, đoán từ chữ quanh nó. */
  hint: () => string;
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

/** Tên trường đứng ngay trước một giá trị JSON: `"token": "` cho ra `token`. */
export const fieldBefore = (text: string): string =>
  /["']?([^"'\s{},:]+)["']?\s*[:=]\s*["']?$/.exec(text.slice(-200))?.[1] ?? '';
