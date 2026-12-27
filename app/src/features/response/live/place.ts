/** Ngắn hơn chừng này thì người dùng chưa kịp đọc gì, nên khung response mở từ đầu như thường. */
const SEEN = 1000;
const MOST_KEPT = 20;

/** Vị trí của dòng trên cùng (số ký tự với chữ, điểm ảnh với danh sách), hoặc `end` khi đang đi theo phần mới nhất. */
export type Place = number | 'end';

const places = new Map<string, Place>();

type Shape = 'text' | 'events';

/** Nhớ chỗ đang đọc, để response nhận xong thì không bị đưa về đầu. */
export function leaveAt(shape: Shape, id: string, place: Place, since: number): void {
  if (Date.now() - since < SEEN) return;
  const key = `${shape} ${id}`;
  places.delete(key);
  places.set(key, place);
  if (places.size > MOST_KEPT) places.delete(places.keys().next().value ?? '');
}

/** Lấy ra một lần, để lần mở sau theo chỗ người dùng tự cuộn tới. */
export function takePlace(shape: Shape, id: string): Place | undefined {
  const key = `${shape} ${id}`;
  const place = places.get(key);
  places.delete(key);
  return place;
}
