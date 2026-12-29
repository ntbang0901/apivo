import type { Pair } from '@/engine/api';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { HeaderName } from './HeaderName';
import { ReadRow, ReadTable } from './ReadTable';

interface Props {
  title?: string;
  pairs: Pair[];
  /** The context menu of a row. */
  menu?: (pair: Pair) => MenuEntry[];
}

/** Headers or trailers, in wire order. */
export function Pairs({ title, pairs, menu }: Props) {
  if (!pairs.length) return null;
  const table = (
    <ReadTable title={title} bare>
      {pairs.map(({ name, ...rest }, index) => (
        <ReadRow
          key={index}
          index={index}
          {...rest}
          name={<HeaderName name={name} />}
          line={name}
        />
      ))}
    </ReadTable>
  );
  if (!menu) return table;
  const items = (target: Element) => {
    const pair = pairs[Number(target.closest<HTMLElement>('[data-row]')?.dataset.row ?? -1)];
    return pair ? menu(pair) : [];
  };
  return (
    <ContextMenu items={items}>
      <div>{table}</div>
    </ContextMenu>
  );
}
