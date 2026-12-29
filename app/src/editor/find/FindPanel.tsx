import type { FindHost } from './extension';
import { FindBox } from './FindBox';
import { useFind } from './useFind';

interface Props {
  host: FindHost;
  /** For JSON text, field names or values can be searched separately. */
  json: boolean;
  readOnly: boolean;
}

/** The find box of a CodeMirror editor. */
export function FindPanel({ host, json, readOnly }: Props) {
  const find = useFind(host, json, readOnly);
  return <FindBox find={find} json={json} room={() => host.view.dom.clientWidth} autoFocus />;
}
