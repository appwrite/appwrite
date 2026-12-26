import { describe, expect, test } from 'bun:test'
import {
  isLegacyConsolePath,
  rewriteLegacyConsolePath,
} from '@/lib/legacy-console-path'
import { resolvePostAuthRedirect } from '@/lib/post-auth-navigation'
import {
  CONSOLE_ENTRY_PATH,
  isConsoleRedirectHopPath,
  isRootRedirectPath,
} from '@/lib/root-guest-redirect'
import { isSearchNonIndexablePath } from '@/lib/seo/non-indexable-paths'
import { getProductionRobotsTxt } from '@/lib/seo/robots'
import { shouldShowInitialLoaderForPath } from '@/hooks/use-initial-loader'

describe('Console entry path', () => {
  test('is a route of its own, not a legacy console link', () => {
    expect(CONSOLE_ENTRY_PATH).toBe('/console')
    expect(isLegacyConsolePath('/console')).toBe(false)
    expect(isLegacyConsolePath('/console/')).toBe(false)
  })

  test('legacy console deep links are still rewritten', () => {
    expect(isLegacyConsolePath('/console/project-fra-abc123/auth')).toBe(true)
    expect(isLegacyConsolePath('/console/organization-abc/billing')).toBe(true)
    expect(rewriteLegacyConsolePath('/console/organization-abc/billing')).toBe(
      '/organizations/abc/billing',
    )
  })

  test('a legacy link with nothing after the prefix opens the Console entry', () => {
    expect(rewriteLegacyConsolePath('/console/')).toBe('/console')
    expect(rewriteLegacyConsolePath('/console/onboarding')).toBe('/console')
  })

  test('is a blank redirect hop, and only `/` can be the homepage', () => {
    expect(isConsoleRedirectHopPath('/console')).toBe(true)
    expect(isConsoleRedirectHopPath('/console/')).toBe(true)
    expect(isConsoleRedirectHopPath('/app')).toBe(true)
    expect(isConsoleRedirectHopPath('/organizations/abc')).toBe(false)
    expect(isRootRedirectPath('/console')).toBe(false)
    expect(isRootRedirectPath('/')).toBe(true)
  })

  test('does not show the branded loader while it redirects', () => {
    expect(shouldShowInitialLoaderForPath('/console', false)).toBe(false)
    expect(shouldShowInitialLoaderForPath('/', false)).toBe(false)
    expect(shouldShowInitialLoaderForPath('/organizations/abc', false)).toBe(
      true,
    )
  })

  test('is the default after sign-in, never a destination to carry', () => {
    expect(resolvePostAuthRedirect('/console')).toBeUndefined()
    expect(resolvePostAuthRedirect('/')).toBeUndefined()
    expect(resolvePostAuthRedirect('/organizations/abc')).toBe(
      '/organizations/abc',
    )
  })
})

describe('pages kept out of search', () => {
  test('OAuth2 consent and device authorization are not indexable', () => {
    expect(isSearchNonIndexablePath('/oauth2/consent')).toBe(true)
    expect(isSearchNonIndexablePath('/oauth2/consent/')).toBe(true)
    expect(isSearchNonIndexablePath('/oauth2/device')).toBe(true)
  })

  test('the Console entry is not indexable', () => {
    expect(isSearchNonIndexablePath('/console')).toBe(true)
  })

  test('the homepage and docs about OAuth2 stay indexable', () => {
    expect(isSearchNonIndexablePath('/')).toBe(false)
    expect(isSearchNonIndexablePath('/docs/products/auth/oauth2')).toBe(false)
  })

  // A crawler only honors `noindex` on a page it is allowed to fetch.
  test('robots.txt lets crawlers fetch them to read the noindex', () => {
    const robots = getProductionRobotsTxt()
    expect(robots).not.toContain('Disallow: /oauth2')
    expect(robots).not.toContain('Disallow: /console')
  })
})
