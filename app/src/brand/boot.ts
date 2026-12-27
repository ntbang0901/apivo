import { APP_NAME } from './name.ts';
import { namingMarkup, stageSize, VIEW_BOX } from './naming.ts';

/**
 * Khung đầu tiên của app, nằm sẵn trong `index.html` để có hình trước khi JavaScript chạy. React viết
 * câu đang làm vào `#boot-words` rồi gỡ cả khối khi app dùng được.
 */
export function bootMarkup(): string {
  const stage = namingMarkup((part) => `boot-${part}`, { writing: true });
  const { width, height } = stageSize(72);
  return (
    `<div id="boot">` +
    `<svg class="mark naming" viewBox="${VIEW_BOX}" width="${width}" height="${height}" role="img" aria-label="${APP_NAME}">${stage}</svg>` +
    `<div id="boot-words"></div>` +
    `</div>`
  );
}

export function fillPage(html: string, style: string): string {
  return html
    .replaceAll('%APP_NAME%', APP_NAME)
    .replace('<!--boot-->', () => `<style>${style}</style>${bootMarkup()}`);
}
