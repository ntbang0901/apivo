import { useSidebar } from './areas';
import { sidebarViews, useBar } from './bars';
import { isSection } from './openSections';
import { contributions } from './registry';
import { Safe } from './Safe';
import { SidebarSections } from './SidebarSections';

/** Tab Mục với các mục gập, hoặc danh sách của một biểu tượng khác trên hàng đầu. */
export function Sidebar() {
  const [current] = useSidebar();
  const views = useBar('rail', sidebarViews());
  const view = views.find(({ id, place }) => id === current && place === 'tab');
  const View = view?.component;
  if (view && View && !isSection(current)) {
    return (
      <Safe place={`sidebar:${view.id}`}>
        <View />
      </Safe>
    );
  }
  return (
    <>
      {contributions('sidebarHead').map(({ id, component: Head }) => (
        <Safe key={id} place={`sidebarHead:${id}`} small>
          <Head />
        </Safe>
      ))}
      <SidebarSections views={views.filter(({ place }) => place === 'section')} />
    </>
  );
}
