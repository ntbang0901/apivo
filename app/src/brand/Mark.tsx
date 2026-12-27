import { useId } from 'react';
import './mark.css';
import { MARK } from './shape';

/** Từ cỡ này trở xuống thì dùng bản nét dày. */
const SMALL = 20;

interface MarkProps {
  size?: number;
  /** Một màu theo chữ xung quanh. */
  mono?: boolean;
  /** `once` là hiện ra một lần, `loop` là nhúc nhích trong lúc chờ. */
  motion?: 'once' | 'loop';
}

/** Dấu của app. Chỉ để nhìn: chỗ nào cần đọc tên app thì đã có chữ bên cạnh. */
export function Mark({ size = 32, mono, motion }: MarkProps) {
  const own = useId().replace(/\W/g, '');
  const shape = size <= SMALL ? MARK.small : MARK.full;
  return (
    <svg
      className="mark"
      viewBox={shape.viewBox}
      width={size}
      height={size}
      data-mono={mono || undefined}
      data-motion={motion}
      aria-hidden
      // Hình vẽ là hằng của app, không lấy từ đâu vào.
      dangerouslySetInnerHTML={{ __html: shape.markup((part) => `${own}-${part}`) }}
    />
  );
}
