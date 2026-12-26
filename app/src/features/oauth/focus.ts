/** Nút mở khóa ở lần vẽ sau, thường chỉ cách một hai khung hình. */
const FRAMES = 20;

/**
 * Nhớ nơi đang nhận phím, gọi kết quả khi xong việc để trả phím về đó. Nút tự khóa trong lúc làm thì
 * trình duyệt bỏ focus của nó, và hộp thoại cũng không tự trả về được.
 */
export function keepFocus(): () => void {
  const from = document.activeElement;
  const giveBack = (left: number) =>
    requestAnimationFrame(() => {
      const isLost = document.activeElement === document.body;
      if (!isLost || !left || !(from instanceof HTMLElement)) return;
      from.focus();
      giveBack(left - 1);
    });
  return () => void giveBack(FRAMES);
}
