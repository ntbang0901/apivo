import { useSidebar } from './areas';
import { contributions } from './registry';

export function Sidebar() {
  const [current] = useSidebar();
  const views = contributions('sidebar');
  const View = (views.find(({ id }) => id === current) ?? views[0])?.component;
  return View ? <View /> : null;
}
