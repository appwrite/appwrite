import type { BrowserContext, Route } from '@playwright/test'
import { env } from '../config/env'

const endpoint = new URL(env.VITE_APPWRITE_ENDPOINT)

function isLoopback(hostname: string): boolean {
  return (
    hostname === 'localhost' ||
    hostname.endsWith('.localhost') ||
    hostname === '127.0.0.1' ||
    hostname === '[::1]'
  )
}

function isEndpoint(url: URL): boolean {
  return (
    url.protocol === endpoint.protocol &&
    (url.hostname === endpoint.hostname ||
      url.hostname.endsWith(`.${endpoint.hostname}`))
  )
}

async function forward(route: Route): Promise<void> {
  const request = route.request()
  const { origin } = await request.allHeaders()
  try {
    const response = await route.fetch({
      headers: {
        ...request.headers(),
        origin: endpoint.origin,
        referer: `${endpoint.origin}/`,
      },
      maxRedirects: 0,
    })
    await route.fulfill({
      response,
      headers: {
        ...response.headers(),
        ...(origin && {
          'access-control-allow-origin': origin,
          'access-control-allow-credentials': 'true',
        }),
      },
    })
  } catch {
    await route.abort('failed').catch(() => undefined)
  }
}

/**
 * A public console refuses loopback origins for the console session, so the
 * console served from localhost reaches a remote endpoint as if it ran on the
 * endpoint's own origin, and gets CORS headers for its real origin back.
 */
export async function proxyConsoleOrigin(
  context: BrowserContext,
): Promise<void> {
  if (isLoopback(endpoint.hostname)) return
  await context.route(isEndpoint, forward)
}
