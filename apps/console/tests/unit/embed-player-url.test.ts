import { afterAll, describe, expect, mock, test } from 'bun:test'
import * as actualSdk from '@/lib/appwrite/sdk'
import {
  getVideoEmbedPlayerQuery,
  parseEmbedPlayerRegion,
} from '@/lib/videos/embed-player-url'

/**
 * The public player page serves visitors who cannot look the project up, so
 * its link carries the project's region. Playback requested without it goes to
 * the global API host, where the CDN stores no segment.
 */
describe('parseEmbedPlayerRegion', () => {
  test('reads a region code', () => {
    expect(parseEmbedPlayerRegion('fra')).toBe('fra')
    expect(parseEmbedPlayerRegion(' NYC ')).toBe('nyc')
    expect(parseEmbedPlayerRegion('us-east-1')).toBe('us-east-1')
  })

  test.each([
    'evil.example',
    'evil.example/',
    'fra.evil.example',
    'fra/',
    'fra:8080',
    'user@fra',
    'fra region',
    '',
    'a'.repeat(33),
    null,
    undefined,
    7,
  ])('refuses %p, which would name another host or none', (value) => {
    expect(parseEmbedPlayerRegion(value)).toBeUndefined()
  })
})

describe('embed player link', () => {
  // Copy the real module now: the namespace import is live and points at the mock once it is set.
  const realSdk = { ...actualSdk }

  afterAll(() => {
    mock.module('@/lib/appwrite/sdk', () => realSdk)
  })

  /** The unit run has no fixed endpoint, so each case states the host it is about. */
  function mockInstance(
    endpoint: (region?: string) => string,
    regions: Record<string, string>,
  ) {
    mock.module('@/lib/appwrite/sdk', () => ({
      ...realSdk,
      getApiEndpoint: endpoint,
      getProjectRegion: (projectId: string) => regions[projectId],
    }))
  }

  const cloud = (region?: string) =>
    region
      ? `https://${region}.cloud.appwrite.io/v1`
      : 'https://cloud.appwrite.io/v1'
  const selfHosted = () => 'https://appwrite.example.com/v1'

  test('carries the region where it selects another API host', () => {
    mockInstance(cloud, { regional: 'fra' })

    expect(getVideoEmbedPlayerQuery('regional')).toBe(
      '?project=regional&region=fra',
    )
    expect(getVideoEmbedPlayerQuery('regional', { start: 30 })).toBe(
      '?project=regional&region=fra&start=30',
    )
  })

  test('has no region for a project with none registered', () => {
    mockInstance(cloud, {})

    expect(getVideoEmbedPlayerQuery('plain')).toBe('?project=plain')
  })

  test('has no region where every project shares one API host', () => {
    mockInstance(selfHosted, { local: 'default' })

    expect(getVideoEmbedPlayerQuery('local')).toBe('?project=local')
  })

  test('leaves out a registered region that is not a host label', () => {
    mockInstance(cloud, { odd: 'fra.evil.example' })

    expect(getVideoEmbedPlayerQuery('odd')).toBe('?project=odd')
  })
})
