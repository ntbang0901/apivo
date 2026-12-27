/** File nằm trong app nên gần như có ngay. Hỏng thì vẽ bằng font của máy, đừng giữ app lại. */
const PATIENCE = 400;

const NEEDED = [
  "400 13px 'Inter Variable'",
  "600 13px 'Inter Variable'",
  "400 12px 'IBM Plex Mono'",
];

/**
 * Đợi font trước lần vẽ đầu. Vẽ rồi font mới tới thì mọi hàng chữ đổi bề rộng cùng lúc, còn khung soạn
 * và terminal thì đo sai cỡ chữ. Mỗi font có file riêng cho chữ có dấu, nên mẫu thử phải có cả hai.
 */
export async function fontsReady(): Promise<void> {
  const loading = Promise.all(NEEDED.map((font) => document.fonts.load(font, 'a\u1ea1')));
  const enough = new Promise((done) => setTimeout(done, PATIENCE));
  await Promise.race([loading.catch(() => {}), enough]);
}
