import type { TabData } from '@/state/tabs';
import { Safe } from './Safe';
import { labelOf } from './tabNames';

/**
 * The tab's icon and name, drawn by the feature. If it breaks only the name is lost; the window still works.
 */
export function TabLabel({ tab }: { tab: TabData }) {
  const Label = labelOf(tab);
  return (
    Label && (
      <Safe place={`label:${tab.type}`} of={tab.id} small>
        <Label tab={tab} />
      </Safe>
    )
  );
}
