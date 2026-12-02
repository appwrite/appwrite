import { describe, expect, test } from 'bun:test'
import { QueryClient } from '@tanstack/react-query'
import {
  getApiEndpoint,
  getProjectApiEndpoint,
  getProjectRegion,
  setProjectRegion,
  setProjectRegionHint,
} from '@/lib/appwrite/sdk'
import { ensureProjectRegion } from '@/lib/project-region'

/**
 * The public player reads a project's region from its link, which anyone can
 * write. That value may pick the host for a project nothing is known about,
 * but it must not replace a region the project itself reported, and it must
 * not pass for one: a later visit to the project in the same tab still has to
 * look the project up.
 */
describe('project region hint', () => {
  test('picks the host of a project with no registered region', () => {
    setProjectRegionHint('hinted', 'fra')

    expect(getProjectApiEndpoint('hinted')).toBe(getApiEndpoint('fra'))
  })

  test('is not a registered region', () => {
    setProjectRegionHint('unverified', 'fra')

    expect(getProjectRegion('unverified')).toBeUndefined()
  })

  test('does not replace a registered region', () => {
    setProjectRegion('known', 'nyc')
    setProjectRegionHint('known', 'fra')

    expect(getProjectRegion('known')).toBe('nyc')
    expect(getProjectApiEndpoint('known')).toBe(getApiEndpoint('nyc'))
  })

  test('gives way to the region found when the project is looked up', async () => {
    const queryClient = new QueryClient()
    queryClient.setQueryData(['project', 'visited'], {
      $id: 'visited',
      region: 'nyc',
    })
    setProjectRegionHint('visited', 'fra')

    await ensureProjectRegion(queryClient, 'visited')

    expect(getProjectRegion('visited')).toBe('nyc')
    expect(getProjectApiEndpoint('visited')).toBe(getApiEndpoint('nyc'))
  })
})
