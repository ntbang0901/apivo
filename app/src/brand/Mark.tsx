import { useId } from 'react';
import './mark.css';
import { MARK, type MarkLook } from './shape';

/** At this size and below the heavier cut is used. */
const SMALL = 20;

interface MarkProps extends MarkLook {
  size?: number;
}

/** The app's mark. Decorative: wherever the name has to be read, there is text beside it. */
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
      // The shape is a constant of the app and comes from no input.
      dangerouslySetInnerHTML={{ __html: shape.markup((part) => `${own}-${part}`, look) }}
    />
  );
}
