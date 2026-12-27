// Mặc lại theme của lần mở trước ngay, trong lúc còn đợi phần ruột đọc cài đặt. Chữ do
// `src/state/theme.ts` ghi. Chưa có gì thì CSS tự chọn theme mặc định theo máy.
try {
  const worn = JSON.parse(localStorage.getItem('s1post.theme'));
  if (worn) {
    const night = window.matchMedia('(prefers-color-scheme: dark)').matches;
    document.documentElement.dataset.theme = worn.fixed || (night ? worn.night : worn.day);
  }
} catch {
  // Không đọc được thì thôi, cài đặt thật tới ngay sau đó.
}
