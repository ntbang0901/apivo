// Chạy trước lần vẽ đầu tiên, nên nền đã đúng sáng hay tối mà người dùng chọn. Trang không cho viết
// script thẳng trong HTML, vì vậy nó là một file.
(() => {
  const chosen = localStorage.getItem('theme');
  const isDark =
    chosen === 'dark' || (chosen !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.dataset.theme = isDark ? 'dark' : 'light';
})();
