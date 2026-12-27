import { APP_NAME } from './name.ts';
import { MARK } from './shape.ts';

/**
 * Khung đầu tiên của app, nằm sẵn trong `index.html` để có hình trước khi JavaScript chạy. React viết
 * câu đang làm vào `#boot-words` rồi gỡ cả khối khi app dùng được.
 */
export function bootMarkup(): string {
  const mark = MARK.full.markup((part) => `boot-${part}`);
  return (
    `<div id="boot">` +
    `<svg class="mark" viewBox="${MARK.full.viewBox}" width="56" height="56" data-motion="loop" aria-hidden="true">${mark}</svg>` +
    `<div id="boot-words"></div>` +
    `</div>`
  );
}

export function fillPage(html: string, style: string): string {
  return html
    .replaceAll('%APP_NAME%', APP_NAME)
    .replace('<!--boot-->', () => `<style>${style}</style>${bootMarkup()}`);
}
