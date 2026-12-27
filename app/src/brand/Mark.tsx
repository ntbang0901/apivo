import { useId } from 'react';
import './mark.css';
import { MARK, type MarkLook } from './shape';

/** Từ cỡ này trở xuống thì dùng bản nét dày. */
const SMALL = 20;

interface MarkProps extends MarkLook {
  size?: number;
}

/** Dấu của app. Chỉ để nhìn: chỗ nào cần đọc tên app thì đã có chữ bên cạnh. */
export function Mark({ size = 32, mono, writing }: MarkProps) {
  const own = useId().replace(/\W/g, '');
  const shape = size <= SMALL ? MARK.small : MARK.full;
  const look = { mono: mono ?? false, writing: writing ?? false };
  return (
    <svg
      className="mark"
      viewBox={shape.viewBox}
      width={size}
      height={size}
      aria-hidden
      // Hình vẽ là hằng của app, không lấy từ đâu vào.
      dangerouslySetInnerHTML={{ __html: shape.markup((part) => `${own}-${part}`, look) }}
    />
  );
}
