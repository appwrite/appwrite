/**
 * Destinations the header account menu links to that are also pages of this app.
 * The menu hides the entry matching the page you are already on.
 */
export type AccountMenuSection = 'home' | 'docs' | 'changelog'

const ACCOUNT_MENU_SECTION_PATHS: readonly (readonly [
  AccountMenuSection,
  string,
])[] = [
  ['home', '/home'],
  ['docs', '/docs'],
  ['changelog', '/changelog'],
]

/** Resolves which account-menu destination `pathname` already is, if any. */
export function getActiveAccountMenuSection(
  pathname: string,
): AccountMenuSection | null {
  const normalized = pathname.split('?')[0]?.split('#')[0] ?? pathname
  const trimmed = normalized.replace(/\/+$/, '') || '/'
  // `/` is the homepage for a signed-in visitor too; `/home` is its alias.
  if (trimmed === '/') return 'home'

  for (const [section, base] of ACCOUNT_MENU_SECTION_PATHS) {
    if (trimmed === base || trimmed.startsWith(`${base}/`)) return section
  }

  return null
}

/**
 * Ordered account-menu destinations, minus the page you are already on.
 * The header renders these in this order; keep the JSX in sync. The console
 * link sits at the top of the menu on every page, so it is not listed here.
 */
export function getAccountMenuLinks(pathname: string): AccountMenuSection[] {
  const active = getActiveAccountMenuSection(pathname)

  return ACCOUNT_MENU_SECTION_PATHS.map(([section]) => section).filter(
    (section) => section !== active,
  )
}
