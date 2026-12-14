/**
 * Keep at most one Tailwind v4 `@layer utilities` stylesheet active after
 * cross-shell SPA navigation (marketing <-> Console).
 *
 * Initial loads only fetch one shell stylesheet (`marketing.css` on public
 * pages, `console-app.css` on Console routes). If a user later navigates
 * between shells client-side, Vite appends the other shell's CSS without
 * removing the first. Because `console-app.css` is a strict superset of
 * `marketing.css`, disabling the marketing stylesheet whenever `console-app.css`
 * is present guarantees a single ordered `@layer utilities` in every direction.
 *
 * The other shell's CSS can also arrive without a navigation: hovering a link
 * preloads its route, and Vite appends that route's stylesheet then. A
 * marketing sheet appended after `console-app.css` wins every tie, so its plain
 * utilities (`w-full`, `flex-col`) beat Console-only container variants
 * (`@[700px]:w-auto`). The guard therefore runs again whenever a stylesheet
 * finishes loading, not only when a shell mounts.
 */
function identifyShellSheet(
  sheet: CSSStyleSheet,
): 'console' | 'marketing' | null {
  try {
    const rules = sheet.cssRules
    for (let i = 0; i < rules.length; i++) {
      const rule = rules[i]
      if (!(rule instanceof CSSStyleRule)) continue
      if (rule.selectorText.includes('data-appwrite-css="console"')) {
        return 'console'
      }
      if (rule.selectorText.includes('data-appwrite-css="marketing"')) {
        return 'marketing'
      }
    }
    return null
  } catch {
    // Cross-origin CDN stylesheet without `crossorigin` attribute: fall back to href.
    const href = sheet.href ?? ''
    if (href.includes('/console-shell-') || href.includes('/console-app-')) {
      return 'console'
    }
    if (
      href.includes('/marketing-shell-') ||
      href.includes('/marketing-') ||
      href.includes('/use-site-tools-')
    ) {
      return 'marketing'
    }
    return null
  }
}

let watchingStylesheets = false

/** Reconcile again each time a stylesheet is added to the document. */
function watchStylesheets(): void {
  if (watchingStylesheets || typeof MutationObserver === 'undefined') return
  watchingStylesheets = true

  new MutationObserver((records) => {
    for (const record of records) {
      for (const node of Array.from(record.addedNodes)) {
        if (node instanceof HTMLLinkElement && node.rel === 'stylesheet') {
          // A link has no `sheet` until its file has loaded.
          node.addEventListener('load', reconcileShellStylesheets, {
            once: true,
          })
        } else if (node instanceof HTMLStyleElement) {
          reconcileShellStylesheets()
        }
      }
    }
  }).observe(document.head, { childList: true })
}

export function reconcileShellStylesheets(): void {
  if (typeof document === 'undefined') return
  watchStylesheets()
  let hasConsoleSheet = false
  const marketingSheets: CSSStyleSheet[] = []

  for (const sheet of Array.from(document.styleSheets)) {
    const kind = identifyShellSheet(sheet)
    if (kind === 'console') {
      sheet.disabled = false
      hasConsoleSheet = true
    } else if (kind === 'marketing') {
      marketingSheets.push(sheet)
    }
  }

  if (hasConsoleSheet) {
    for (const sheet of marketingSheets) {
      sheet.disabled = true
    }
  }
}
