import { useEffect, useId, useRef, useState } from 'react';
import './mark.css';
import { HOLD, MORPH, namingMarkup, playNaming, stageSize, VIEW_BOX } from './naming';

export { HOLD, MORPH };

/**
 * Tên app biến thành dấu, chạy một lần. `settled` là đã xem rồi, đứng yên ở dấu. Chỉ để nhìn: chỗ dùng
 * nó đã có chữ nhắc tên.
 */
export function NameToMark({ size = 72, settled = false }: { size?: number; settled?: boolean }) {
  const own = useId().replace(/\W/g, '');
  // Đổi giữa chừng thì không chạy lại, và không được ghi đè lên khung đang vẽ.
  const [first] = useState(() => ({
    settled,
    // Hình vẽ là hằng của app, không lấy từ đâu vào.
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
