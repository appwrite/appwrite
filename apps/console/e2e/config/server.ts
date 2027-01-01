/**
 * Environment of the console that e2e builds and serves. Build values only:
 * the build must not need the test account's secrets.
 */
export const SERVER_ENV = {
  VITE_APPWRITE_ENDPOINT: process.env.VITE_APPWRITE_ENDPOINT || '',
  PUBLIC_CONSOLE_MODE: process.env.PUBLIC_CONSOLE_MODE || '',
  PUBLIC_APPWRITE_MULTI_REGION: process.env.PUBLIC_APPWRITE_MULTI_REGION || '',
  VITE_STRIPE_PUBLISHABLE_KEY: process.env.VITE_STRIPE_PUBLISHABLE_KEY || '',
  // Cloud profile enables native / dedicated database feature flags.
  VITE_CONSOLE_PROFILE: process.env.VITE_CONSOLE_PROFILE || 'cloud',
  VITE_CONSOLE_FINGERPRINT_KEY: process.env.VITE_CONSOLE_FINGERPRINT_KEY || '',
  // Left empty so the backend's `_APP_USAGE_STATS` decides, which is what
  // the self-hosted lane asserts against.
  VITE_CONSOLE_USAGE_STATS: process.env.VITE_CONSOLE_USAGE_STATS || '',
  // Pre-launch locks the app to /init; e2e must keep the full console/site reachable.
  VITE_CONSOLE_PRE_LAUNCH: process.env.VITE_CONSOLE_PRE_LAUNCH || 'false',
  // Floating promo cards come and go by date and cover what tests click.
  VITE_CONSOLE_POPUP_BANNERS: process.env.VITE_CONSOLE_POPUP_BANNERS || 'false',
}
