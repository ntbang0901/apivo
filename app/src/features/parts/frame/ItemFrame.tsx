import type { ReactNode } from 'react';
import { Halves } from './Halves';
import styles from './ItemFrame.module.css';
import { ItemHeader } from './ItemHeader';
import { ItemSections } from './ItemSections';

interface Props {
  id: string;
  /** Đứng trên cùng, ví dụ lời báo bản gốc đã mất. */
  notice?: ReactNode;
  /** Đứng sau tên, ví dụ huy hiệu theo bản gốc. */
  badge?: ReactNode;
  /** Thanh địa chỉ. Ô gõ địa chỉ nằm trong phần tử mang `data-address`. */
  address: ReactNode;
  /** Chen dưới hàng tên mục, theo mục đang mở. */
  underSections?: (section: string) => ReactNode;
  /** Nửa dưới: response, hoặc danh sách tin nhắn. */
  answer: ReactNode;
  /** Đang gửi hay đang nối. */
  busy: boolean;
}

/** Khung soạn một mục có địa chỉ: tên, thanh địa chỉ, các mục phải điền, và phần trả lời. */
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
