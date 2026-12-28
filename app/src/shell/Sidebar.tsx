import { ListTree } from 'lucide-react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { useSidebar } from './areas';
import { showAllItems, sidebarViews, useBar } from './bars';
import { contributions } from './registry';
import { Safe } from './Safe';
import { SidebarSections } from './SidebarSections';

/** Tab Mục với các mục gập, hoặc danh sách của một biểu tượng khác trên hàng đầu. */
export function Sidebar() {
  const [current] = useSidebar();
  const views = useBar('rail', sidebarViews());
  const view = views.find(({ id, place }) => id === current && place === 'tab');
  const View = view?.component;
  if (view && View) {
    return (
      <Safe place={`sidebar:${view.id}`}>
        <View />
      </Safe>
    );
  }
  const sections = views.filter(({ place }) => place === 'section');
  return (
    <>
      {contributions('sidebarHead').map(({ id, component: Head }) => (
        <Safe key={id} place={`sidebarHead:${id}`} small>
          <Head />
        </Safe>
      ))}
      {sections.length > 0 ? (
        <SidebarSections views={sections} />
      ) : (
        <EmptyState
          icon={ListTree}
          title={t('Every section is hidden')}
          actions={<Button onClick={() => showAllItems('rail')}>{t('Show all sections')}</Button>}
        >
          {t('Right-click the row of icons above to pick the sections you want.')}
        </EmptyState>
      )}
    </>
  );
}
