import { GLOBALS, nameOf } from '@/state/tree';
import { ItemName } from '@/ui/ItemName';

interface Props {
  id: string;
  name: string | undefined;
}

/** Tên một phần tử của workspace. File biến toàn cục không có tên riêng nên mang tên chung. */
export const NodeName = ({ id, name }: Props) =>
  id === GLOBALS ? nameOf({ id, name: '' }) : <ItemName name={name} />;
