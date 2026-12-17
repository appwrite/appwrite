import { describe, expect, test } from 'bun:test'
import {
  DEFAULT_ONBOARDING_PROMPT_PLATFORM,
  fillOnboardingPrompt,
  getOnboardingPromptLaunch,
  ONBOARDING_FIRST_PROMPTS,
  ONBOARDING_PROMPT_LAUNCH,
  ONBOARDING_PROMPT_PLATFORMS,
  pickOnboardingFirstPrompt,
} from '../../src/lib/onboarding/connect'
import {
  canViewOnboarding,
  getNextOnboardingStep,
  getPreviousOnboardingStep,
  ONBOARDING_NEW_ACCOUNT_WINDOW_MS,
  ONBOARDING_STEPS,
  resolveOnboardingStep,
  shouldOpenOnboarding,
  startOnboardingPrefs,
} from '../../src/lib/onboarding/flow'
import {
  EMPTY_ONBOARDING_PREFS,
  mergeOnboardingPrefsIntoPrefs,
  ONBOARDING_DETAIL_MAX_LENGTH,
  parseOnboardingPrefs,
  removeOnboardingPrefsFromPrefs,
  USER_PREFS_KEY_ONBOARDING,
  type OnboardingPrefs,
} from '../../src/lib/user-prefs-keys'

const NOW = Date.parse('2026-11-27T12:00:00.000Z')
const SIGNUP = 'signup' as const
const CURRENT = 'current' as const

function account(
  createdAgoMs: number,
  onboarding?: Partial<OnboardingPrefs>,
  extra: { labels?: string[] } = {},
) {
  return {
    $createdAt: new Date(NOW - createdAgoMs).toISOString(),
    prefs: onboarding
      ? mergeOnboardingPrefsIntoPrefs(
          {},
          { ...EMPTY_ONBOARDING_PREFS, ...onboarding },
        )
      : {},
    ...extra,
  }
}

describe('parseOnboardingPrefs', () => {
  test('defaults when the key is missing or malformed', () => {
    for (const prefs of [
      undefined,
      {},
      { [USER_PREFS_KEY_ONBOARDING]: '' },
      { [USER_PREFS_KEY_ONBOARDING]: '{not json' },
      { [USER_PREFS_KEY_ONBOARDING]: 42 },
    ]) {
      expect(parseOnboardingPrefs(prefs)).toEqual(EMPTY_ONBOARDING_PREFS)
    }
  })

  test('keeps valid answers, drops invalid ones, and caps free text', () => {
    const parsed = parseOnboardingPrefs({
      [USER_PREFS_KEY_ONBOARDING]: JSON.stringify({
        startedAt: '2026-11-27T10:00:00.000Z',
        step: 'role',
        community: ['github', 'github', 3, '', 'discord'],
        source: 'coding-agent',
        sourceDetail: 'x'.repeat(ONBOARDING_DETAIL_MAX_LENGTH + 50),
        role: '',
        building: 'web',
        projectId: 'project1',
        path: 'agent',
        sdk: 'flutter',
      }),
    })
    expect(parsed.community).toEqual(['github', 'discord'])
    expect(parsed.sourceDetail?.length).toBe(ONBOARDING_DETAIL_MAX_LENGTH)
    expect(parsed.role).toBeNull()
    expect(parsed.building).toEqual([])
    expect(parsed.step).toBe('role')
    expect(parsed.path).toBe('agent')
    expect(parsed.sdk).toBe('flutter')
  })

  test('round-trips through merge and leaves other prefs alone', () => {
    const prefs = mergeOnboardingPrefsIntoPrefs(
      { organization: 'org1' },
      startOnboardingPrefs(new Date(NOW)),
    )
    expect(prefs.organization).toBe('org1')
    expect(parseOnboardingPrefs(prefs).startedAt).toBe(
      new Date(NOW).toISOString(),
    )
    expect(removeOnboardingPrefsFromPrefs(prefs)).toEqual({
      organization: 'org1',
    })
  })
})

describe('shouldOpenOnboarding', () => {
  test('opens for a new account only with the sign-up flow picked', () => {
    expect(shouldOpenOnboarding(account(60_000), SIGNUP, NOW)).toBe(true)
    expect(shouldOpenOnboarding(account(60_000), CURRENT, NOW)).toBe(false)
  })

  test('leaves existing accounts alone', () => {
    const old = account(ONBOARDING_NEW_ACCOUNT_WINDOW_MS + 60_000)
    expect(shouldOpenOnboarding(old, SIGNUP, NOW)).toBe(false)
  })

  test('resumes a started flow until it is finished or left', () => {
    const old = ONBOARDING_NEW_ACCOUNT_WINDOW_MS * 10
    const started = { startedAt: '2026-11-01T00:00:00.000Z' }
    expect(shouldOpenOnboarding(account(old, started), SIGNUP, NOW)).toBe(true)
    expect(
      shouldOpenOnboarding(
        account(60_000, { ...started, completedAt: '2026-11-01T00:05:00Z' }),
        SIGNUP,
        NOW,
      ),
    ).toBe(false)
    expect(
      shouldOpenOnboarding(
        account(60_000, { ...started, dismissedAt: '2026-11-01T00:05:00Z' }),
        SIGNUP,
        NOW,
      ),
    ).toBe(false)
  })

  test('skips the anonymous owner of a Zero project', () => {
    expect(
      shouldOpenOnboarding(
        account(60_000, undefined, { labels: ['zero'] }),
        SIGNUP,
        NOW,
      ),
    ).toBe(false)
  })
})

describe('canViewOnboarding', () => {
  test('lets a started flow render on an older account (debug replay)', () => {
    const replay = account(ONBOARDING_NEW_ACCOUNT_WINDOW_MS * 10, {
      startedAt: '2026-11-27T11:00:00.000Z',
    })
    expect(canViewOnboarding(replay, SIGNUP, NOW)).toBe(true)
  })

  test('never renders with the current onboarding picked', () => {
    const started = account(60_000, { startedAt: '2026-11-27T11:00:00.000Z' })
    expect(canViewOnboarding(started, CURRENT, NOW)).toBe(false)
  })

  test('sends everyone else back to the console', () => {
    expect(
      canViewOnboarding(
        account(ONBOARDING_NEW_ACCOUNT_WINDOW_MS + 60_000),
        SIGNUP,
        NOW,
      ),
    ).toBe(false)
    expect(canViewOnboarding(null, SIGNUP, NOW)).toBe(false)
  })
})

describe('steps', () => {
  test('resume on a known step, else the first one', () => {
    expect(
      resolveOnboardingStep({ ...EMPTY_ONBOARDING_PREFS, step: 'project' }),
    ).toBe('project')
    expect(
      resolveOnboardingStep({ ...EMPTY_ONBOARDING_PREFS, step: 'retired' }),
    ).toBe(ONBOARDING_STEPS[0])
  })

  test('move forward and back in order', () => {
    expect(getPreviousOnboardingStep('community')).toBeNull()
    expect(getNextOnboardingStep('community')).toBe('source')
    expect(getPreviousOnboardingStep('connect')).toBe('project')
    expect(getNextOnboardingStep('connect')).toBeNull()
  })
})

describe('first prompt ideas', () => {
  test('each builds a complete app on Appwrite alone and puts it live', () => {
    for (const prompt of ONBOARDING_FIRST_PROMPTS) {
      expect(prompt.template).toContain('{projectName}')
      expect(prompt.template).toContain('{platform}')
      expect(prompt.template).toContain('{analytics}')
      expect(prompt.template).toContain('using only Appwrite for the backend:')
      expect(prompt.template).toContain('an Appwrite Function')
      expect(prompt.template).toContain('Appwrite Storage')
      expect(prompt.template.endsWith('{launch}')).toBe(true)
      expect(prompt.analytics).toContain('Appwrite Analytics')
    }
  })

  test('web builds go live on Appwrite Sites, mobile ones in a simulator', () => {
    const taskBoard = ONBOARDING_FIRST_PROMPTS.find(
      (prompt) => prompt.id === 'task-board',
    )!
    const blog = ONBOARDING_FIRST_PROMPTS.find(
      (prompt) => prompt.id === 'blog',
    )!
    expect(getOnboardingPromptLaunch(taskBoard, 'web')).toBe(
      ONBOARDING_PROMPT_LAUNCH.web,
    )
    expect(getOnboardingPromptLaunch(blog, 'web')).toBe(
      ONBOARDING_PROMPT_LAUNCH.serverRendered,
    )
    expect(getOnboardingPromptLaunch(blog, 'mobile')).toBe(
      ONBOARDING_PROMPT_LAUNCH.mobile,
    )
    expect(ONBOARDING_PROMPT_LAUNCH.web).toContain('Appwrite Sites')
    expect(ONBOARDING_PROMPT_LAUNCH.mobile).not.toContain('Appwrite Sites')
  })

  test('platforms: TanStack Start first, five web frameworks, then mobile', () => {
    expect(DEFAULT_ONBOARDING_PROMPT_PLATFORM).toBe('tanstack-start')
    expect(ONBOARDING_PROMPT_PLATFORMS[0]!.id).toBe('tanstack-start')
    expect(
      ONBOARDING_PROMPT_PLATFORMS.filter((item) => item.kind === 'web'),
    ).toHaveLength(5)
    expect(
      ONBOARDING_PROMPT_PLATFORMS.filter((item) => item.kind === 'mobile').map(
        (item) => item.id,
      ),
    ).toEqual(['flutter', 'react-native', 'swift', 'kotlin'])
    for (const item of ONBOARDING_PROMPT_PLATFORMS) {
      expect(item.phrase).toContain('{framework}')
    }
  })

  test('open on the idea that fits what they build', () => {
    expect(pickOnboardingFirstPrompt([]).id).toBe('task-board')
    expect(pickOnboardingFirstPrompt(['social']).id).toBe('photo-feed')
    expect(pickOnboardingFirstPrompt(['website']).id).toBe('blog')
    expect(pickOnboardingFirstPrompt(['ecommerce']).id).toBe('listings')
    expect(pickOnboardingFirstPrompt(['other', 'backend', 'saas']).id).toBe(
      'file-sharing',
    )
    expect(pickOnboardingFirstPrompt(['ai']).id).toBe('task-board')
  })

  test('fill in the project, platform, launch and the sentences for products that are on', () => {
    const template =
      'Build it {platform} in "{projectName}".{videos}{analytics} {launch}'
    const platform = { platform: 'with Nuxt', launch: 'Deploy.' }
    expect(fillOnboardingPrompt(template, 'Acme', platform)).toBe(
      'Build it with Nuxt in "Acme". Deploy.',
    )
    expect(
      fillOnboardingPrompt(template, 'Acme', {
        ...platform,
        analytics: 'Track it.',
        videos: 'Stream it.',
      }),
    ).toBe('Build it with Nuxt in "Acme". Stream it. Track it. Deploy.')
  })
})
