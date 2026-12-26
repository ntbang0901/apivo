import type { Pair } from '@/engine/api';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { HeaderName } from './HeaderName';
import { ReadRow, ReadTable } from './ReadTable';

interface Props {
  title?: string;
  pairs: Pair[];
  /** Menu chuột phải của một dòng. */
  menu?: (pair: Pair) => MenuEntry[];
}

/** Header hoặc trailer, đúng thứ tự trên đường truyền. */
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
