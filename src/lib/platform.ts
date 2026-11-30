/**
 * True in the browser build of Hexkit (served at /app and embedded on the
 * landing site's tool pages), false in the desktop app. Fixed at build time,
 * so desktop-only branches are dropped from the web bundle and vice versa.
 */
export const IS_WEB: boolean = __HEXKIT_WEB__;
