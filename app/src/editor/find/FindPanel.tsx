import type { FindHost } from './extension';
import { FindBox } from './FindBox';
import { useFind } from './useFind';

interface Props {
  host: FindHost;
  /** Chữ là JSON thì tìm riêng được tên trường hoặc giá trị. */
  json: boolean;
  readOnly: boolean;
}

/** Ô tìm của một khung soạn CodeMirror. */
export function FindPanel({ host, json, readOnly }: Props) {
  const find = useFind(host, json, readOnly);
  return <FindBox find={find} json={json} room={() => host.view.dom.clientWidth} autoFocus />;
}
