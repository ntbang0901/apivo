/**
 * Chuyển tab sang khung khác là chuyển cả cây DOM của nó, và WebKit đưa mọi chỗ cuộn trong đó về đầu mà
 * không báo sự kiện cuộn nào. Danh sách ảo vẫn tưởng mình ở chỗ cũ nên trắng cho tới khi người dùng
 * cuộn. Ghi nhớ chỗ cuộn rồi đặt lại, việc đặt lại cũng báo cho danh sách biết.
 */
export function keepScroll(area: HTMLElement): () => void {
  const places = new Map<Element, { top: number; left: number }>();
  /**
   * Khung đang khuất, hoặc vừa hiện mà chưa đặt lại chỗ cuộn. Lúc hiện ra, WebKit báo một lượt cuộn về đầu
   * trước cả tin đổi kích thước; ghi nhận nó là quên mất chỗ người dùng đang xem.
   */
  const hidden = new WeakSet<Element>();

  const restore = (element: Element) => {
    const place = places.get(element);
    // Đang ẩn thì đặt không ăn; lúc hiện ra, kích thước đổi sẽ gọi lại.
    if (!place || element.clientHeight === 0) return;
    // Khác 0 là code vừa cuộn tới chỗ mới mà tin báo chưa kịp tới đây, đặt lại sẽ kéo nó về chỗ cũ.
    if (!element.scrollTop) element.scrollTop = place.top;
    if (!element.scrollLeft) element.scrollLeft = place.left;
    // Cả khi chỗ cuộn đã đúng: danh sách ảo gắn lại lúc khung chưa hiện xong thì đọc ra 0, rồi WebKit tự
    // đặt lại chỗ cũ mà không báo gì.
    element.dispatchEvent(new Event('scroll'));
  };
  const shown = new ResizeObserver((entries) => {
    for (const { target } of entries) {
      if (target.clientHeight === 0) hidden.add(target);
      else hidden.delete(target);
      restore(target);
    }
  });
  const moved = new MutationObserver((records) => {
    const added = records.flatMap((record) => [...record.addedNodes]);
    for (const element of places.keys()) {
      if (!element.isConnected) {
        places.delete(element);
        shown.unobserve(element);
      } else if (added.some((node) => node.contains(element))) restore(element);
    }
  });
  const note = ({ target }: Event) => {
    if (!(target instanceof Element) || hidden.has(target)) return;
    if (!places.has(target)) shown.observe(target);
    places.set(target, { top: target.scrollTop, left: target.scrollLeft });
  };

  // Sự kiện cuộn không nổi lên, nên phải bắt ở lượt đi xuống.
  area.addEventListener('scroll', note, { capture: true, passive: true });
  moved.observe(area, { childList: true, subtree: true });
  return () => {
    area.removeEventListener('scroll', note, { capture: true });
    moved.disconnect();
    shown.disconnect();
  };
}
