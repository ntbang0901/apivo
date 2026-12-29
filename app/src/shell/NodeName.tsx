import { GLOBALS, nameOf } from '@/state/tree';
import { ItemName } from '@/ui/ItemName';

interface Props {
  id: string;
  name: string | undefined;
}

/**
 * The name of a workspace item. The global variables file has no name of its own so it carries the common
 * one.
 */
export const NodeName = ({ id, name }: Props) =>
  id === GLOBALS ? nameOf({ id, name: '' }) : <ItemName name={name} />;
