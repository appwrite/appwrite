import type { Page, Request, Route } from '@playwright/test'
import {
  DistributionAiGeneratedState,
  DistributionPlatform,
} from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'
import { DISTRIBUTION_IDS, NOW } from './distribution'

const SHOP = DISTRIBUTION_IDS.apps.shop

const LISTING_SHOP_ANDROID = 'listing0000000000000001'
const LISTING_SHOP_IOS = 'listing0000000000000002'
const LISTING_SHOP_ANDROID_JA = 'listing0000000000000003'

const SCREENSHOT_PHONE = 'screenshot00000000000001'
const SCREENSHOT_ICON = 'screenshot00000000000002'
const SCREENSHOT_IPHONE = 'screenshot00000000000003'

const ANDROID_SETS = [
  'phoneScreenshots',
  'sevenInchScreenshots',
  'tenInchScreenshots',
  'tvScreenshots',
  'wearScreenshots',
  'icon',
  'featureGraphic',
  'tvBanner',
]

const SINGLE_IMAGE_SETS = ['icon', 'featureGraphic', 'tvBanner']

const FIELDS: Record<DistributionPlatform, string[]> = {
  [DistributionPlatform.Android]: ['name', 'shortDescription', 'description'],
  [DistributionPlatform.Ios]: [
    'name',
    'subtitle',
    'description',
    'keywords',
    'promotionalText',
    'supportUrl',
    'marketingUrl',
    'privacyUrl',
  ],
}

export const LISTING_IDS = {
  shopAndroid: LISTING_SHOP_ANDROID,
  shopIos: LISTING_SHOP_IOS,
  shopAndroidJapanese: LISTING_SHOP_ANDROID_JA,
  screenshots: {
    phone: SCREENSHOT_PHONE,
    icon: SCREENSHOT_ICON,
    iphone: SCREENSHOT_IPHONE,
  },
} as const

type Screenshot = {
  $id: string
  set: string
  size: number
  width: number
  height: number
  digest: string
  aiGeneratedState?: DistributionAiGeneratedState
}

function screenshot(
  $id: string,
  set: string,
  aiGeneratedState?: DistributionAiGeneratedState,
): Screenshot {
  return {
    $id,
    set,
    size: 204800,
    width: 1080,
    height: 1920,
    digest: '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
    ...(aiGeneratedState ? { aiGeneratedState } : {}),
  }
}

function listing(
  $id: string,
  platform: DistributionPlatform,
  locale: string,
  fields: Record<string, string>,
  screenshots: Screenshot[],
  revision: number,
): Models.DistributionListing {
  return {
    $id,
    $createdAt: NOW,
    $updatedAt: NOW,
    appId: SHOP,
    platform,
    locale,
    fields,
    screenshots,
    revision,
  }
}

export function listingsFixtures(): Models.DistributionListing[] {
  return [
    listing(
      LISTING_SHOP_ANDROID,
      DistributionPlatform.Android,
      'en-US',
      {
        name: 'Acme Shop',
        shortDescription: 'Shop the Acme catalog.',
        description: 'Browse the Acme catalog and check out in seconds.',
      },
      [
        screenshot(
          SCREENSHOT_PHONE,
          'phoneScreenshots',
          DistributionAiGeneratedState.AiGeneratedStateNotAiGenerated,
        ),
        screenshot(
          SCREENSHOT_ICON,
          'icon',
          DistributionAiGeneratedState.AiGeneratedStateNotAiGenerated,
        ),
      ],
      4,
    ),
    listing(
      LISTING_SHOP_IOS,
      DistributionPlatform.Ios,
      'en-US',
      {
        name: 'Acme Shop',
        subtitle: 'Shopping made simple',
        description: 'Browse the Acme catalog and check out in seconds.',
        keywords: 'shop,catalog,acme',
        supportUrl: 'https://acme.example/support',
      },
      [screenshot(SCREENSHOT_IPHONE, 'iphone67')],
      2,
    ),
    listing(
      LISTING_SHOP_ANDROID_JA,
      DistributionPlatform.Android,
      'ja-JP',
      { name: 'Acme ショップ' },
      [],
      1,
    ),
  ]
}

export type ListingRequest = {
  method: string
  path: string
  body: Record<string, unknown>
}

export type ListingsMockOptions = {
  listings?: Models.DistributionListing[]
}

export type ListingsMock = {
  listings: Models.DistributionListing[]
  requests: ListingRequest[]
}

type Reply = { status: number; body?: unknown }

class Failure {
  constructor(
    readonly code: number,
    readonly type: string,
    readonly message: string,
  ) {}
}

function fail(code: number, type: string, message: string): never {
  throw new Failure(code, type, message)
}

function hex(length: number): string {
  return Array.from({ length }, () =>
    Math.floor(Math.random() * 16).toString(16),
  ).join('')
}

function jsonBody(request: Request): Record<string, unknown> {
  try {
    const body: unknown = request.postDataJSON()
    return body && typeof body === 'object'
      ? (body as Record<string, unknown>)
      : {}
  } catch {
    return {}
  }
}

function dispositionValue(headers: string, marker: string): string | undefined {
  const start = headers.indexOf(marker)
  if (start < 0) return undefined
  const valueStart = start + marker.length
  return headers.slice(valueStart, headers.indexOf('"', valueStart))
}

function multipartBody(request: Request): Record<string, unknown> {
  const type = request.headers()['content-type'] ?? ''
  const data = request.postDataBuffer()
  const marker = 'boundary='
  if (!type.startsWith('multipart/form-data') || !data) return {}
  const boundary = `--${type
    .slice(type.indexOf(marker) + marker.length)
    .split(';')[0]
    .trim()
    .replaceAll('"', '')}`
  const fields: Record<string, unknown> = {}
  let start = data.indexOf(boundary)
  while (start >= 0) {
    const headerStart = start + boundary.length + 2
    const headerEnd = data.indexOf('\r\n\r\n', headerStart)
    const next = data.indexOf(boundary, headerStart)
    if (headerEnd < 0 || next < 0) break
    const headers = data.subarray(headerStart, headerEnd).toString()
    const content = data.subarray(headerEnd + 4, next - 2)
    const name = dispositionValue(headers, ' name="')
    const fileName = dispositionValue(headers, ' filename="')
    if (name) {
      fields[name] =
        fileName === undefined
          ? content.toString()
          : { name: fileName, size: content.length }
    }
    start = next
  }
  return fields
}

function pageOf(
  listings: Models.DistributionListing[],
  url: URL,
): Models.DistributionListingList {
  const queries = [...url.searchParams]
    .filter(([key]) => key.startsWith('queries['))
    .map(
      ([, query]) =>
        JSON.parse(query) as { method: string; values?: unknown[] },
    )
  const value = (method: string, fallback: number) =>
    Number(
      queries.find((query) => query.method === method)?.values?.[0] ?? fallback,
    )
  const sorted = [...listings].sort(
    (left, right) =>
      left.platform.localeCompare(right.platform) ||
      left.locale.localeCompare(right.locale),
  )
  const offset = value('offset', 0)
  return {
    total: sorted.length,
    listings: sorted.slice(offset, offset + value('limit', 25)),
  }
}

export async function mockDistributionListings(
  page: Page,
  { listings: seed }: ListingsMockOptions = {},
): Promise<ListingsMock> {
  const listings = structuredClone(seed ?? listingsFixtures())
  const requests: ListingRequest[] = []

  const find = (appId: string, listingId: string) =>
    listings.find((item) => item.appId === appId && item.$id === listingId) ??
    fail(404, 'distribution_listing_not_found', 'Listing not found.')

  const touch = (
    current: Models.DistributionListing,
    changes: Partial<Models.DistributionListing>,
  ) => {
    Object.assign(current, changes, {
      revision: current.revision + 1,
      $updatedAt: new Date().toISOString(),
    })
    return current
  }

  const validFields = (
    platform: DistributionPlatform,
    fields: unknown,
  ): Record<string, string> => {
    const entries = Object.entries(
      fields && typeof fields === 'object' ? fields : {},
    )
    for (const [field, text] of entries) {
      if (!FIELDS[platform].includes(field) || typeof text !== 'string') {
        fail(
          400,
          'general_argument_invalid',
          `Listing field "${field}" is not supported on ${platform}.`,
        )
      }
    }
    return Object.fromEntries(entries) as Record<string, string>
  }

  const handle = (
    request: Request,
    appId: string,
    segments: string[],
    url: URL,
  ): Reply => {
    const method = request.method()
    const [listingId, child, screenshotId] = segments

    if (!listingId) {
      if (method === 'GET') {
        return {
          status: 200,
          body: pageOf(
            listings.filter((item) => item.appId === appId),
            url,
          ),
        }
      }
      const body = jsonBody(request)
      const platform = Object.values(DistributionPlatform).find(
        (candidate) => candidate === body.platform,
      )
      if (!platform) {
        fail(400, 'general_argument_invalid', 'Invalid `platform` param.')
      }
      const locale = String(body.locale ?? '')
      if (
        listings.some(
          (item) =>
            item.appId === appId &&
            item.platform === platform &&
            item.locale === locale,
        )
      ) {
        fail(
          409,
          'resource_already_exists',
          'A listing with this ID, or for this platform and locale, already exists.',
        )
      }
      const created: Models.DistributionListing = {
        $id: String(body.listingId ?? hex(20)),
        $createdAt: new Date().toISOString(),
        $updatedAt: new Date().toISOString(),
        appId,
        platform,
        locale,
        fields: validFields(platform, body.fields),
        screenshots: [],
        revision: 1,
      }
      listings.push(created)
      return { status: 201, body: created }
    }

    const current = find(appId, listingId)

    if (!child) {
      if (method === 'GET') return { status: 200, body: current }
      if (method === 'PATCH') {
        const body = jsonBody(request)
        return {
          status: 200,
          body: touch(current, {
            fields: validFields(current.platform, body.fields),
          }),
        }
      }
      listings.splice(listings.indexOf(current), 1)
      return { status: 204 }
    }

    const screenshots = current.screenshots as Screenshot[]

    if (method === 'DELETE') {
      const remaining = screenshots.filter((item) => item.$id !== screenshotId)
      if (remaining.length === screenshots.length) {
        fail(
          404,
          'storage_file_not_found',
          'The listing has no screenshot with this ID.',
        )
      }
      touch(current, { screenshots: remaining })
      return { status: 204 }
    }

    const form = multipartBody(request)
    const set = String(form.set ?? '')
    const state = form.aiGeneratedState
    const android = current.platform === DistributionPlatform.Android
    if (android && !ANDROID_SETS.includes(set)) {
      fail(
        400,
        'general_argument_invalid',
        'An Android screenshot set must be a Google Play image type.',
      )
    }
    if (android && state === undefined) {
      fail(
        400,
        'general_argument_invalid',
        'Android screenshots need an AI-generated state.',
      )
    }
    if (!android && state !== undefined) {
      fail(
        400,
        'general_argument_invalid',
        'Only Android screenshots carry an AI-generated state.',
      )
    }
    if (
      android &&
      SINGLE_IMAGE_SETS.includes(set) &&
      screenshots.some((item) => item.set === set)
    ) {
      fail(
        400,
        'general_argument_invalid',
        `The ${set} set holds a single image. Delete the current one first.`,
      )
    }
    const file = form.file as { size: number } | undefined
    const added: Screenshot = {
      ...screenshot(
        String(form.screenshotId ?? hex(20)),
        set,
        android ? (state as DistributionAiGeneratedState) : undefined,
      ),
      size: file?.size ?? 0,
    }
    return {
      status: 201,
      body: touch(current, { screenshots: [...screenshots, added] }),
    }
  }

  await page.route(
    '**/v1/distribution/apps/*/listings**',
    async (route: Route) => {
      const request = route.request()
      const url = new URL(request.url())
      const headers = {
        'access-control-allow-origin': request.headers()['origin'] ?? '*',
        'access-control-allow-credentials': 'true',
        'access-control-allow-headers': '*',
        'access-control-allow-methods': '*',
      }
      if (request.method() === 'OPTIONS') {
        return route.fulfill({ status: 204, headers })
      }
      const [, , , , appId, , ...segments] = url.pathname.split('/')
      if (!appId || url.pathname.split('/')[5] !== 'listings') {
        return route.fallback()
      }
      const method = request.method()
      requests.push({
        method,
        path: url.pathname.slice('/v1'.length),
        body:
          segments[1] === 'screenshots' && method === 'POST'
            ? multipartBody(request)
            : jsonBody(request),
      })
      let reply: Reply
      try {
        reply = handle(request, appId, segments, url)
      } catch (error) {
        if (!(error instanceof Failure)) throw error
        reply = {
          status: error.code,
          body: {
            message: error.message,
            code: error.code,
            type: error.type,
            version: '2.0.0',
          },
        }
      }
      return reply.body === undefined
        ? route.fulfill({ status: reply.status, headers })
        : route.fulfill({
            status: reply.status,
            headers: { ...headers, 'content-type': 'application/json' },
            body: JSON.stringify(reply.body),
          })
    },
  )

  return { listings, requests }
}
