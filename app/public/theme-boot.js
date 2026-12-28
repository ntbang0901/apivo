// Puts the last theme back at once, while the engine is still reading the settings. `src/state/theme.ts`
// writes the stored value; without one, CSS picks the default theme for the system.
try {
  const worn = JSON.parse(localStorage.getItem('s1post.theme'));
  if (worn) {
    const night = window.matchMedia('(prefers-color-scheme: dark)').matches;
    document.documentElement.dataset.theme = worn.fixed || (night ? worn.night : worn.day);
  }
} catch {
  // Unreadable is fine: the real settings arrive right after.
}
