import type { ReactNode } from 'react';
import { Halves } from './Halves';
import styles from './ItemFrame.module.css';
import { ItemHeader } from './ItemHeader';
import { ItemSections } from './ItemSections';

interface Props {
  id: string;
  /** Stands on top, for example a notice that the original is gone. */
  notice?: ReactNode;
  /** Stands after the name, for example the badge of following an original. */
  badge?: ReactNode;
  /** The address bar. The address input sits in the element carrying `data-address`. */
  address: ReactNode;
  /** Slipped under the item name row, by open section. */
  underSections?: (section: string) => ReactNode;
  /** The lower half: response, or message list. */
  answer: ReactNode;
  /** Sending or connecting. */
  busy: boolean;
}

/** The editor of an item with an address: name, address bar, sections to fill in, and the answer. */
export function ItemFrame({ id, notice, badge, address, underSections, answer, busy }: Props) {
  return (
    <div className={styles.editor} data-item-editor>
      {notice}
      <ItemHeader id={id} badge={badge} />
      {address}
      <Halves
        id={id}
        sections={<ItemSections id={id} under={underSections} />}
        answer={answer}
        busy={busy}
      />
    </div>
  );
}
