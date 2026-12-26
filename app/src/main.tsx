import './styles/tokens.css';
import './styles/base.css';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { connect } from './engine/client';
import { httpTransport } from './engine/http';
import { FEATURES } from './features';
import { adoptPlatform } from './platform';
import { App } from './shell/App';
import { shell } from './shell/feature';
import { register } from './shell/registry';
import { startAutosave } from './state/autosave';
import { saveBeforeLeaving } from './state/leaving';
import { startAt } from './state/opening';
import './state/look';
import './state/recent';
import './state/windows';

const TOKEN = 'token';
const asked = new URLSearchParams(location.hash.slice(1));

/** Mã vào cửa của `s1post-bridge` nằm trong địa chỉ lần đầu, rồi được giấu khỏi thanh địa chỉ. */
function takeToken(): string {
  const given = asked.get(TOKEN);
  if (given) {
    sessionStorage.setItem(TOKEN, given);
    history.replaceState(null, '', location.pathname);
  }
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
await joinEngine();
saveBeforeLeaving();
startAutosave();
void startAt(asked.get('workspace'));
const root = document.getElementById('root');
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
