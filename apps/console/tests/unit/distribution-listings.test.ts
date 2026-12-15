import { describe, expect, test } from 'bun:test'
import {
  DistributionAiGeneratedState,
  DistributionPlatform,
} from '@appwrite.io/console'
import type { Models } from '@appwrite.io/console'
import {
  ANDROID_SCREENSHOT_SETS,
  LISTING_FIELDS,
  availableScreenshotSets,
  draftFields,
  isScreenshotFile,
  isSingleImageSet,
  listingDraft,
  listingFields,
  listingLocaleError,
  listingUpdate,
  screenshotGroups,
  screenshotSetError,
  screenshotSetLabel,
  type ListingScreenshot,
} from '@/lib/distribution/listings'

function screenshot(
  $id: string,
  set: string,
  aiGeneratedState?: DistributionAiGeneratedState,
): ListingScreenshot {
  return {
    $id,
    set,
    size: 1024,
    width: 1080,
    height: 1920,
    digest: 'digest',
    ...(aiGeneratedState ? { aiGeneratedState } : {}),
  }
}

function listing(
  platform: DistributionPlatform,
  fields: Record<string, unknown>,
): Models.DistributionListing {
  return {
    $id: 'listing1',
    $createdAt: '2026-11-20T12:00:00.000+00:00',
    $updatedAt: '2026-11-20T12:00:00.000+00:00',
    appId: 'app1',
    platform,
    locale: 'en-US',
    fields,
    screenshots: [],
    revision: 1,
  }
}

describe('listing fields', () => {
  test('follow the fields each store accepts', () => {
    expect(LISTING_FIELDS[DistributionPlatform.Android]).toEqual([
      'name',
      'shortDescription',
      'description',
    ])
    expect(LISTING_FIELDS[DistributionPlatform.Ios]).toEqual([
      'name',
      'subtitle',
      'description',
      'keywords',
      'promotionalText',
      'supportUrl',
      'marketingUrl',
      'privacyUrl',
    ])
  })

  test('read only the string fields of the listing platform', () => {
    const fields = listingFields(
      listing(DistributionPlatform.Android, {
        name: 'Shop',
        subtitle: 'Not on Android',
        description: 42,
      }),
    )
    expect(fields).toEqual({ name: 'Shop' })
  })

  test('fill a draft with every platform field', () => {
    expect(
      listingDraft(DistributionPlatform.Android, { name: 'Shop' }),
    ).toEqual({ name: 'Shop', shortDescription: '', description: '' })
  })

  test('drop empty and blank fields and fields of another platform', () => {
    expect(
      draftFields(DistributionPlatform.Android, {
        name: 'Shop',
        shortDescription: '   ',
        description: '',
        keywords: 'shop',
      }),
    ).toEqual({ name: 'Shop' })
  })

  test('keep the text as written', () => {
    expect(
      draftFields(DistributionPlatform.Ios, { description: ' Line one\n' }),
    ).toEqual({ description: ' Line one\n' })
  })
})

describe('listing updates', () => {
  const current = { name: 'Shop', description: 'Buy things.' }

  test('report no change for an untouched draft', () => {
    const update = listingUpdate(
      DistributionPlatform.Android,
      current,
      listingDraft(DistributionPlatform.Android, current),
    )
    expect(update.changed).toEqual([])
    expect(update.fields).toEqual(current)
  })

  test('send every kept field, since an update replaces them all', () => {
    const update = listingUpdate(DistributionPlatform.Android, current, {
      ...listingDraft(DistributionPlatform.Android, current),
      shortDescription: 'A shop.',
    })
    expect(update.changed).toEqual(['shortDescription'])
    expect(update.fields).toEqual({
      name: 'Shop',
      shortDescription: 'A shop.',
      description: 'Buy things.',
    })
  })

  test('treat a cleared field as a change that removes it', () => {
    const update = listingUpdate(DistributionPlatform.Android, current, {
      ...listingDraft(DistributionPlatform.Android, current),
      description: '  ',
    })
    expect(update.changed).toEqual(['description'])
    expect(update.fields).toEqual({ name: 'Shop' })
  })
})

describe('listing screenshots', () => {
  test('mark the Google Play image types that hold one image', () => {
    expect(ANDROID_SCREENSHOT_SETS.filter(isSingleImageSet)).toEqual([
      'icon',
      'featureGraphic',
      'tvBanner',
    ])
    expect(isSingleImageSet('phoneScreenshots')).toBe(false)
  })

  test('offer a single-image type only while it is empty', () => {
    const sets = availableScreenshotSets([
      screenshot('a', 'icon'),
      screenshot('b', 'phoneScreenshots'),
    ])
    expect(sets).not.toContain('icon')
    expect(sets).toContain('phoneScreenshots')
    expect(sets).toContain('featureGraphic')
  })

  test('group Android screenshots in Google Play order', () => {
    const groups = screenshotGroups(DistributionPlatform.Android, [
      screenshot('a', 'tvBanner'),
      screenshot('b', 'phoneScreenshots'),
      screenshot('c', 'phoneScreenshots'),
    ])
    expect(
      groups.map((group) => [
        group.set,
        group.screenshots.map((item) => item.$id),
      ]),
    ).toEqual([
      ['phoneScreenshots', ['b', 'c']],
      ['tvBanner', ['a']],
    ])
  })

  test('group iOS screenshots in upload order', () => {
    const groups = screenshotGroups(DistributionPlatform.Ios, [
      screenshot('a', 'iphone'),
      screenshot('b', 'ipad'),
      screenshot('c', 'iphone'),
    ])
    expect(groups.map((group) => group.set)).toEqual(['iphone', 'ipad'])
    expect(groups[0].screenshots.map((item) => item.$id)).toEqual(['a', 'c'])
  })

  test('label Google Play image types and keep other sets as they are', () => {
    expect(screenshotSetLabel('phoneScreenshots')).toBe('Phone screenshots')
    expect(screenshotSetLabel('iphone')).toBe('iphone')
  })

  test('take a placement group of 1 to 128 characters', () => {
    expect(screenshotSetError('iphone')).toBeNull()
    expect(screenshotSetError(' ')).not.toBeNull()
    expect(screenshotSetError('a'.repeat(128))).toBeNull()
    expect(screenshotSetError('a'.repeat(129))).not.toBeNull()
  })

  test('measure a placement group without its surrounding spaces', () => {
    expect(screenshotSetError(` ${'a'.repeat(128)} `)).toBeNull()
  })

  test('accept PNG and JPEG files only', () => {
    expect(isScreenshotFile('home.PNG')).toBe(true)
    expect(isScreenshotFile('home.jpeg')).toBe(true)
    expect(isScreenshotFile('home.jpg')).toBe(true)
    expect(isScreenshotFile('home.webp')).toBe(false)
  })

  test('take a locale of at most 16 characters', () => {
    expect(listingLocaleError('en-US')).toBeNull()
    expect(listingLocaleError('a'.repeat(17))).not.toBeNull()
  })

  test('measure a locale without its surrounding spaces', () => {
    expect(listingLocaleError(` ${'a'.repeat(16)} `)).toBeNull()
  })
})
