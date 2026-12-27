import { contributions } from './registry';
import { Safe } from './Safe';

/** Những chỗ mà các tính năng cùng gắn thành phần nhỏ của mình vào, cạnh nhau. */
type Slot =
  | 'responseTools'
  | 'responseNotices'
  | 'emptyResponses'
  | 'environmentFacts'
  | 'groupTools'
  | 'editorNotices';

/** Mọi phần gắn vào một chỗ. Phần nào hỏng thì chỉ phần đó biến mất. */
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
