import { contributions } from './registry';
import { Safe } from './Safe';

/** The places where several features attach their small parts side by side. */
type Slot =
  | 'responseTools'
  | 'responseNotices'
  | 'emptyResponses'
  | 'environmentFacts'
  | 'groupTools'
  | 'editorNotices'
  | 'itemMarks';

/** Every part attached to one place. A broken one disappears alone. */
export function Parts({ of, id, side }: { of: Slot; id: string; side?: 'left' | 'right' }) {
  const parts = contributions(of).filter(
    (part) => !side || (('side' in part && part.side) || 'right') === side,
  );
  return parts.map(({ id: part, component: Part }) => (
    <Safe key={part} place={`${of}:${part}`} of={id} small>
      <Part id={id} />
    </Safe>
  ));
}
