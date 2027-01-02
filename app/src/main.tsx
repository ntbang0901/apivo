import './styles/fonts.css';
import './styles/tokens.css';
import 'virtual:themes.css';
import './styles/base.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { connect } from './engine/client';
import { httpTransport } from './engine/http';
import { FEATURES } from './features';
import { adoptPlatform, platform } from './platform';
import { App } from './shell/App';
import { shell } from './shell/feature';
import { register } from './shell/registry';
import { Safe } from './shell/Safe';
import { appearIfSlow } from './shell/Starting';
import { begin } from './state/arrivals';
import { startAutosave } from './state/autosave';
import { saveBeforeLeaving } from './state/leaving';
import { watchMishaps } from './state/mishaps';
import './state/look';
import './state/recent';
import './state/title';
import './state/windows';
import { fontsReady } from './styles/fonts';
import { keepTyped } from './ui/keepTyped';

const TOKEN = 'token';
const asked = new URLSearchParams(location.hash.slice(1));
// The access token must not stay in the address bar. Neither must the folder: reloading has to return to the
// open workspace, not the initial folder.
if (location.hash) history.replaceState(null, '', location.pathname);

/** The `apivo-bridge` access token is only in the address on first opening. */
function takeToken(): string {
  const given = asked.get(TOKEN);
  if (given) sessionStorage.setItem(TOKEN, given);
  return given ?? sessionStorage.getItem(TOKEN) ?? '';
}

async function joinEngine(): Promise<void> {
  if (!('__TAURI_INTERNALS__' in window)) return connect(httpTransport(takeToken()));
  const [{ tauriTransport }, { tauriPlatform }] = await Promise.all([
    import('./engine/tauri'),
    import('./platform/tauri'),
  ]);
  connect(tauriTransport());
  adoptPlatform(tauriPlatform);
}

register(shell, ...FEATURES);
await Promise.all([joinEngine(), fontsReady()]);
appearIfSlow(() => platform.appear?.());
watchMishaps();
keepTyped();
saveBeforeLeaving();
startAutosave();
begin(asked.get('workspace'));
const root = document.getElementById('root');
if (root) {
  createRoot(root).render(
    <StrictMode>
      <Safe place="app">
        <App />
      </Safe>
    </StrictMode>,
  );
}
