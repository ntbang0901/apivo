/**
 * The app name everywhere users see it in the interface. Crate, command, link, data folder and file extension
 * names are another matter: the engine still uses the old name, and changing it here makes copied commands
 * fail. `tauri.conf.json` and `APP_NAME` of `apivo-core` must match, and a test holds them to it. In
 * on-screen sentences write `{app}`, `{cli}`, `{manifest}`, `{scanList}`; `t()` fills them in.
 */
export const APP_NAME = 'apivo';

/** The app is still being tried out. Remove this word and its uses at the official release. */
export const STAGE = 'beta';

/** The version as users read it, for example `0.2.2 beta`. */
export const shownVersion = (version: string): string => version && `${version} ${STAGE}`;

/** The name before the rename: links, files and choices that carry it are still read. */
export const OLD_NAME = 's1post';

/** The command typed in a terminal. */
export const COMMAND = 'apivo';

/** The start of a link to one item, for example `apivo://open?…`. */
export const LINK_SCHEME = 'apivo';

/** The file that marks a folder as a workspace. */
export const MANIFEST = 'apivo.yaml';

/** The same file in a workspace made before the rename, until the user renames it. */
export const EARLIER_MANIFEST = 's1post.yaml';

/** The file listing values ignored by secret scanning. */
export const SCAN_LIST = '.apivo-scan';

/** The list kept beside {@link EARLIER_MANIFEST}. */
export const EARLIER_SCAN_LIST = '.s1post-scan';

/** The environment variable carrying the vault password for the command line. */
export const VAULT_PASSWORD_VARIABLE = 'APIVO_VAULT_PASSWORD';

/** The page listing every release. */
export const RELEASES_PAGE = 'https://github.com/ntbang0901/apivo/releases';
