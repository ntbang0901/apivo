import { useSession } from './session';

/**
 * State kept only in memory and per workspace: put away on switching, taken out on return. Returns the
 * function editing one workspace's state, even while it is put away.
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
