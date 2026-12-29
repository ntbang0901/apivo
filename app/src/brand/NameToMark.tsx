import { useEffect, useId, useRef, useState } from 'react';
import './mark.css';
import { HOLD, MORPH, namingMarkup, playNaming, stageSize, VIEW_BOX } from './naming';

export { HOLD, MORPH };

/**
 * The app name turns into the mark, once. `settled` means it was already seen and stays on the mark.
 * Decorative: whoever uses it has text naming the app.
 */
export function NameToMark({ size = 72, settled = false }: { size?: number; settled?: boolean }) {
  const own = useId().replace(/\W/g, '');
  // A change midway does not restart it, and must not overwrite the frame being drawn.
  const [first] = useState(() => ({
    settled,
    // The shape is a constant of the app and comes from no input.
    markup: { __html: namingMarkup((part) => `${own}-${part}`, { t: settled ? 1 : 0 }) },
  }));
  const stage = useRef<SVGSVGElement>(null);
  useEffect(() => {
    if (!first.settled && stage.current) return playNaming(stage.current);
  }, [first]);
  return (
    <svg
      ref={stage}
      className="mark naming"
      viewBox={VIEW_BOX}
      {...stageSize(size)}
      aria-hidden
      dangerouslySetInnerHTML={first.markup}
    />
  );
}
