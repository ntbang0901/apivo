/** Elements that fetch or show something from elsewhere without being asked. */
const FETCHING = 'img, picture, source, video, audio, track, iframe, object, embed, svg, math';
const OPENABLE = /^https?:\/\//i;

/**
 * Makes HTML built from an agent's words safe to read: nothing is fetched, a picture becomes a line
 * with its address, and a link shows where it goes. The document it is parsed into loads nothing.
 */
export function untrusted(html: string, visible: (text: string) => string): string {
  const page = new DOMParser().parseFromString(html, 'text/html');
  for (const element of page.body.querySelectorAll(FETCHING)) {
    const address = element.getAttribute('src') ?? element.getAttribute('data') ?? '';
    const line = address ? `[${element.localName}: ${visible(address)}]` : '';
    element.replaceWith(page.createTextNode(line));
  }
  for (const link of page.body.querySelectorAll('a')) {
    const address = link.getAttribute('href') ?? '';
    const words = link.textContent ?? '';
    const isSame = [words, `http://${words}`, `https://${words}`, `mailto:${words}`].includes(
      address,
    );
    if (!OPENABLE.test(address)) link.removeAttribute('href');
    if (address && !isSame) link.after(page.createTextNode(` (${visible(address)})`));
  }
  for (const code of page.body.querySelectorAll('code')) {
    code.textContent = visible(code.textContent ?? '');
  }
  return page.body.innerHTML;
}
