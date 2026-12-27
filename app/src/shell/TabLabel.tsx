import type { TabData } from '@/state/tabs';
import { Safe } from './Safe';
import { labelOf } from './tabNames';

/** Biểu tượng và tên của tab, do tính năng vẽ. Nó hỏng thì chỉ mất tên, cửa sổ vẫn dùng được. */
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
