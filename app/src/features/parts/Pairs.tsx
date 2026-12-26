import type { Pair } from '@/engine/api';
import { HeaderName } from './HeaderName';
import { ReadRow, ReadTable } from './ReadTable';

/** Header hoặc trailer, đúng thứ tự trên đường truyền. */
export function Pairs({ title, pairs }: { title?: string; pairs: Pair[] }) {
  if (!pairs.length) return null;
  return (
    <ReadTable title={title} bare>
      {pairs.map(({ name, ...rest }, index) => (
        <ReadRow key={index} {...rest} name={<HeaderName name={name} />} line={name} />
      ))}
    </ReadTable>
  );
}
