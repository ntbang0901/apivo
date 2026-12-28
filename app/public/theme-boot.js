// Puts the last theme back at once, while the engine is still reading the settings. `src/state/theme.ts`
// writes the stored value; without one, CSS picks the default theme for the system.
// Ids that releases up to 0.2 stored here. The settings that follow already carry the new ones.
const renamed = {
  'cam-sang': 'ember-light',
  'cam-toi': 'ember-dark',
  'ro-net-sang': 'high-contrast-light',
  'ro-net-toi': 'high-contrast-dark',
  'solarized-sang': 'solarized-light',
  'solarized-toi': 'solarized-dark',
  'suong-som': 'morning-mist',
  'vai-cham': 'indigo-cloth',
  'neon-than': 'neon-charcoal',
};
try {
  const worn = JSON.parse(localStorage.getItem('s1post.theme'));
  if (worn) {
    const night = window.matchMedia('(prefers-color-scheme: dark)').matches;
    const id = worn.fixed || (night ? worn.night : worn.day);
    document.documentElement.dataset.theme = renamed[id] ?? id;
  }
} catch {
  // Unreadable is fine: the real settings arrive right after.
}
