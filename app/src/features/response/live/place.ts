/** Shorter than this the user read nothing, so the response pane opens from the top as usual. */
const SEEN = 1000;
const MOST_KEPT = 20;

/**
 * The position of the top line (characters for text, pixels for lists), or `end` while following the newest.
 */
export type Place = number | 'end';

const places = new Map<string, Place>();

type Shape = 'text' | 'events';

/** Remembers the reading place, so finishing does not send you back to the top. */
export function leaveAt(shape: Shape, id: string, place: Place, since: number): void {
  if (Date.now() - since < SEEN) return;
  const key = `${shape} ${id}`;
  places.delete(key);
  places.set(key, place);
  if (places.size > MOST_KEPT) places.delete(places.keys().next().value ?? '');
}

/** Taken once, so the next open follows where the user scrolls. */
export function takePlace(shape: Shape, id: string): Place | undefined {
  const key = `${shape} ${id}`;
  const place = places.get(key);
  places.delete(key);
  return place;
}
