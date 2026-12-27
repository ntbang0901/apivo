import { useId } from 'react';
import './mark.css';
import { MARK } from './shape';

/** Từ cỡ này trở xuống thì dùng bản nét dày. */
const SMALL = 20;

export interface MarkProps {
  size?: number;
  /** Một màu theo chữ xung quanh. */
  mono?: boolean;
  /** `once` là hiện ra một lần, `loop` là nhúc nhích trong lúc chờ. */
  motion?: 'once' | 'loop';
  /** Đọc cho trình đọc màn hình. Để trống khi tên app đã nằm ngay cạnh. */
  label?: string;
}

/** Dấu của app. */
export function Mark({ size = 32, mono, motion, label }: MarkProps) {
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
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      // Hình vẽ là hằng của app, không lấy từ đâu vào.
      dangerouslySetInnerHTML={{ __html: shape.markup((part) => `${own}-${part}`) }}
    />
  );
}
