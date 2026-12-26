import { useSidebar } from './areas';
import { contributions } from './registry';
import { Safe } from './Safe';

export function Sidebar() {
  const [current] = useSidebar();
  const views = contributions('sidebar');
  const view = views.find(({ id }) => id === current) ?? views[0];
  if (!view) return null;
  const View = view.component;
  return (
    <Safe place={`sidebar:${view.id}`}>
      <View />
    </Safe>
  );
}
