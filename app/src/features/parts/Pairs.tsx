import type { Pair } from '@/engine/api';
import { ReadRow, ReadTable } from './ReadTable';

/** Header hoặc trailer, đúng thứ tự trên đường truyền. */
export function Pairs({ title, pairs }: { title?: string; pairs: Pair[] }) {
  return (
    <ReadTable title={title} bare>
      {pairs.map((pair, index) => (
        <ReadRow key={index} {...pair} />
      ))}
    </ReadTable>
  );
}
