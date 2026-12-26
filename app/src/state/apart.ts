import { useSession } from './session';

/**
 * Trạng thái chỉ nằm trong bộ nhớ và riêng cho từng workspace: sang workspace khác thì cất đi, quay
 * lại thì lấy ra. Trả về hàm sửa trạng thái của một workspace, kể cả khi nó đang được cất.
 */
export function keepApart<S>(
  read: () => S,
  show: (state: S) => void,
): (workspace: string | null, change: (state: S) => S) => void {
  const initial = read();
  const away = new Map<string | null, S>();
  let place: string | null = null;
  useSession.subscribe(({ workspace }) => {
    if (!workspace || workspace.id === place) return;
    away.set(place, read());
    place = workspace.id;
    show(away.get(place) ?? initial);
  });
  return (workspace, change) => {
    if (workspace === place) show(change(read()));
    else away.set(workspace, change(away.get(workspace) ?? initial));
  };
}
