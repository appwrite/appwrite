import { describe, expect, test } from 'bun:test'
import { AnalyticsPropertyType } from '@appwrite.io/console'
import { ANALYTICS_PROPERTY_TYPE_META } from '@/lib/analytics-wizard/property-types'
import {
  ANALYTICS_PLATFORMS,
  buildAnalyticsInstallGuide,
  buildAnalyticsSnippets,
  buildCustomEventSnippets,
} from '@/lib/analytics-wizard/snippets'

const input = {
  endpoint: 'https://fra.cloud.appwrite.io/v1',
  projectId: 'project-1',
  trackingId: 'property-1',
  domain: 'example.com',
}

describe('analytics snippets', () => {
  test('mobile properties offer the mobile SDKs, web properties keep web', () => {
    expect(
      ANALYTICS_PROPERTY_TYPE_META[AnalyticsPropertyType.Mobile].platforms,
    ).toEqual(['flutter', 'react-native', 'apple', 'android', 'rest'])
    expect(
      ANALYTICS_PROPERTY_TYPE_META[AnalyticsPropertyType.Web].platforms,
    ).toEqual(['web', 'rest'])
  })

  test.each(ANALYTICS_PLATFORMS.filter((platform) => platform !== 'rest'))(
    '%s splits the install step from the code',
    (platform) => {
      const guide = buildAnalyticsInstallGuide(platform, input)
      expect(guide.install).not.toBeNull()
      expect(guide.code.code).toContain(input.trackingId)
      expect(buildCustomEventSnippets(platform, input)).toHaveLength(1)
    },
  )

  test('mobile SDK snippets use each released Tracking API', () => {
    const code = (platform: (typeof ANALYTICS_PLATFORMS)[number]) =>
      buildAnalyticsSnippets(platform, input)
        .map((block) => block.code)
        .join('\n')

    expect(code('apple')).toContain(
      'Tracking(Analytics(client), propertyId: "property-1")',
    )
    expect(code('apple')).toContain('tracking.screenView("Checkout"')
    expect(code('android')).toContain(
      'Tracking(Analytics(client), "property-1")',
    )
    expect(code('android')).toContain('sdk-for-android:')
    expect(code('react-native')).toContain(
      "new Tracking(new Analytics(client), 'property-1')",
    )
    expect(code('react-native')).toContain(
      '{...trackNavigation(tracking, navigationRef)}',
    )
  })
})
