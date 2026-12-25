import { Halves } from './Halves';
import styles from './RequestEditor.module.css';
import { RequestHeader } from './RequestHeader';
import { UrlBar } from './UrlBar';

/** Khung soạn một request, kèm response của nó. */
export function RequestEditor({ id }: { id: string }) {
  return (
    <div className={styles.editor}>
      <RequestHeader id={id} />
      <UrlBar id={id} />
      <Halves id={id} />
    </div>
  );
}
