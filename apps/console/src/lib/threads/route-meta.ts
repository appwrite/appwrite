import { asRouteHead } from '@/lib/seo/route-head'
import type { DiscordAuthor, DiscordThread } from './types'
import {
  getThreadsAuthorMetaTags as buildThreadsAuthorMetaTags,
  getThreadsIndexMetaTags as buildThreadsIndexMetaTags,
  getThreadsThreadMetaTags as buildThreadsThreadMetaTags,
} from './seo'

type MetaTag = Record<string, string>

function asRouteMetaTags(tags: readonly MetaTag[]): MetaTag[] {
  return [...tags]
}

export function getThreadsIndexRouteMetaTags() {
  return asRouteMetaTags(buildThreadsIndexMetaTags())
}

export function getThreadsThreadRouteMetaTags(
  thread: DiscordThread,
  canonicalUrl: string,
) {
  return asRouteMetaTags(buildThreadsThreadMetaTags(thread, canonicalUrl))
}

export function getThreadsAuthorRouteMetaTags(
  author: DiscordAuthor,
  canonicalUrl: string,
) {
  return asRouteMetaTags(buildThreadsAuthorMetaTags(author, canonicalUrl))
}

export function getThreadsIndexRouteHead() {
  return asRouteHead(getThreadsIndexRouteMetaTags())
}

export function getThreadsThreadRouteHead(
  thread: DiscordThread,
  canonicalUrl: string,
) {
  return asRouteHead(getThreadsThreadRouteMetaTags(thread, canonicalUrl), {
    canonicalHref: canonicalUrl,
  })
}

export function getThreadsAuthorRouteHead(
  author: DiscordAuthor,
  canonicalUrl: string,
) {
  return asRouteHead(getThreadsAuthorRouteMetaTags(author, canonicalUrl), {
    canonicalHref: canonicalUrl,
  })
}
