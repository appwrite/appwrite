/**
 * Content for the onboarding flow's last step: first prompts for people
 * building with a coding agent. The SDK path's first requests live in
 * first-request.ts.
 */

export type OnboardingIdeaId =
  | 'task-board'
  | 'photo-feed'
  | 'team-chat'
  | 'file-sharing'
  | 'blog'
  | 'listings'

export type OnboardingFirstPrompt = {
  id: OnboardingIdeaId
  label: string
  /**
   * `{projectName}` is replaced after translation; `{platform}` takes the
   * picked platform's phrase, `{launch}` how it goes live on that platform,
   * and `{analytics}` and `{videos}` the sentences below when those products
   * are on.
   */
  template: string
  /** Web builds deploy with server-side rendering (a blog's SEO). */
  serverRendered?: boolean
  /** What to track with Appwrite Analytics, once it is available. */
  analytics: string
  /** What Appwrite Videos adds, once it is available. */
  videos?: string
  /** "What are you building?" answers this idea fits, to open on it. */
  building: string[]
}

/**
 * One small, complete app per idea that Appwrite runs end to end on its own,
 * picked from what developers build most (tutorials, competitors' starters,
 * our own project names). Each names the Appwrite products it uses and
 * deploys a Function; web builds end live on Appwrite Sites, mobile ones in a
 * simulator.
 */
export const ONBOARDING_FIRST_PROMPTS: OnboardingFirstPrompt[] = [
  {
    id: 'task-board',
    label: 'Task board',
    template:
      'Build a team task board {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Teams to invite teammates, an Appwrite Databases table for tasks with To do, Doing, and Done columns, Appwrite Realtime so changes show up for everyone instantly, Appwrite Storage for file attachments, and an Appwrite Function that runs every night to archive tasks finished more than a week ago.{analytics} {launch}',
    analytics: 'Track visits, sign-ups, and new tasks with Appwrite Analytics.',
    building: ['internal', 'saas', 'web'],
  },
  {
    id: 'photo-feed',
    label: 'Photo feed',
    template:
      'Build a photo sharing app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Storage for photo uploads with resized previews, Appwrite Databases tables for posts and likes, Appwrite Realtime so new posts and likes appear instantly, and an Appwrite Function that runs every hour to rank trending posts by recent likes.{videos}{analytics} {launch}',
    analytics:
      'Track visits, sign-ups, posts, and likes with Appwrite Analytics.',
    videos: 'Let people post short videos too, streamed with Appwrite Videos.',
    building: ['social', 'mobile'],
  },
  {
    id: 'team-chat',
    label: 'Team chat',
    template:
      'Build a team chat app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Databases tables for channels and messages, Appwrite Realtime so messages arrive instantly, Appwrite Presences to show who is online and who is typing, Appwrite Storage for image attachments, and an Appwrite Function that posts a welcome message when someone joins a channel.{analytics} {launch}',
    analytics:
      'Track visits, sign-ups, and messages sent with Appwrite Analytics.',
    building: [],
  },
  {
    id: 'file-sharing',
    label: 'File sharing',
    template:
      'Build a file sharing app {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth for email sign-up and login, Appwrite Storage for uploads with file previews, Appwrite Databases tables for folders and shares, share links that expire using Appwrite Storage file tokens, and an Appwrite Function that runs every night to remove expired shares.{analytics} {launch}',
    analytics:
      'Track visits, sign-ups, uploads, and shares with Appwrite Analytics.',
    building: ['backend'],
  },
  {
    id: 'blog',
    label: 'Blog',
    template:
      'Build a blog {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: Appwrite Auth so authors can sign up and log in, an Appwrite Databases table for posts with drafts and a publish date, Appwrite Storage for cover images with resized previews, and an Appwrite Function that runs every few minutes to publish scheduled posts on time.{analytics} {launch}',
    serverRendered: true,
    analytics:
      'Track visits, post reads, and sign-ups with Appwrite Analytics.',
    building: ['website'],
  },
  {
    id: 'listings',
    label: 'Listings',
    template:
      'Build a listings marketplace {platform} in my Appwrite project "{projectName}", using only Appwrite for the backend: an Appwrite Databases table for listings with search and filters by price and location, Appwrite Storage for listing photos with resized previews, Appwrite Auth so people can sign up and save favorites, and an Appwrite Function that seeds 20 sample listings so the app is not empty.{analytics} {launch}',
    analytics:
      'Track visits, listing views, and favorites with Appwrite Analytics.',
    building: ['ecommerce'],
  },
]

/**
 * A first prompt for the project: the platform's phrase and launch sentence
 * in place, and the optional sentences when their products are available, or
 * left out.
 */
export function fillOnboardingPrompt(
  template: string,
  projectName: string,
  sentences: {
    platform?: string
    launch?: string
    analytics?: string | null
    videos?: string | null
  } = {},
): string {
  return template
    .replaceAll('{platform}', sentences.platform ?? '')
    .replaceAll('{launch}', sentences.launch ?? '')
    .replaceAll('{projectName}', projectName)
    .replaceAll('{videos}', sentences.videos ? ` ${sentences.videos}` : '')
    .replaceAll(
      '{analytics}',
      sentences.analytics ? ` ${sentences.analytics}` : '',
    )
}

export type OnboardingPromptPlatform = {
  id: string
  /** The framework's name, as the prompt and the picker show it. */
  label: string
  /** `FrameworkIcon` key. */
  icon: string
  kind: 'web' | 'mobile'
  /** How the prompt names it; `{framework}` is the label. */
  phrase: string
  /** Where it runs, beside the name in the picker (iOS, Android). */
  hint?: string
}

/**
 * Platforms the first prompt can target: the top web frameworks and the
 * mobile ones Appwrite has SDKs for. TanStack Start opens by default.
 */
export const ONBOARDING_PROMPT_PLATFORMS: OnboardingPromptPlatform[] = [
  {
    id: 'tanstack-start',
    label: 'TanStack Start',
    icon: 'tanstack-start',
    kind: 'web',
    phrase: 'with {framework}',
  },
  {
    id: 'nextjs',
    label: 'Next.js',
    icon: 'nextjs',
    kind: 'web',
    phrase: 'with {framework}',
  },
  {
    id: 'nuxt',
    label: 'Nuxt',
    icon: 'nuxt',
    kind: 'web',
    phrase: 'with {framework}',
  },
  {
    id: 'sveltekit',
    label: 'SvelteKit',
    icon: 'sveltekit',
    kind: 'web',
    phrase: 'with {framework}',
  },
  {
    id: 'angular',
    label: 'Angular',
    icon: 'angular',
    kind: 'web',
    phrase: 'with {framework}',
  },
  {
    id: 'flutter',
    label: 'Flutter',
    icon: 'flutter',
    kind: 'mobile',
    phrase: 'for mobile with {framework}',
  },
  {
    id: 'react-native',
    label: 'React Native',
    icon: 'react-native',
    kind: 'mobile',
    phrase: 'for mobile with {framework}',
  },
  {
    id: 'swift',
    label: 'Swift',
    icon: 'swift',
    kind: 'mobile',
    phrase: 'for iOS with {framework}',
    hint: 'iOS',
  },
  {
    id: 'kotlin',
    label: 'Kotlin',
    icon: 'kotlin',
    kind: 'mobile',
    phrase: 'for Android with {framework}',
    hint: 'Android',
  },
]

export const DEFAULT_ONBOARDING_PROMPT_PLATFORM = 'tanstack-start'

/** "Other": a framework typed in, or the agent's pick when left empty. */
export const ONBOARDING_OTHER_PROMPT_PLATFORM = {
  id: 'other',
  phrase: 'with {framework}',
  unnamedPhrase: 'with a framework of your choice',
} as const

/** How the app goes live: on Appwrite Sites for the web, else a simulator. */
export const ONBOARDING_PROMPT_LAUNCH = {
  web: 'Deploy it on Appwrite Sites and send me the live URL.',
  serverRendered:
    'Deploy it on Appwrite Sites with server-side rendering and send me the live URL.',
  mobile: 'Run it in a simulator and tell me how to open it on my phone.',
} as const

export function getOnboardingPromptLaunch(
  prompt: Pick<OnboardingFirstPrompt, 'serverRendered'>,
  kind: OnboardingPromptPlatform['kind'],
): string {
  if (kind === 'mobile') return ONBOARDING_PROMPT_LAUNCH.mobile
  return prompt.serverRendered
    ? ONBOARDING_PROMPT_LAUNCH.serverRendered
    : ONBOARDING_PROMPT_LAUNCH.web
}

/**
 * The idea to open on: the first one that fits what they said they build,
 * in the order they picked, else the first idea.
 */
export function pickOnboardingFirstPrompt(
  building: readonly string[],
): OnboardingFirstPrompt {
  for (const answer of building) {
    const match = ONBOARDING_FIRST_PROMPTS.find((prompt) =>
      prompt.building.includes(answer),
    )
    if (match) return match
  }
  return ONBOARDING_FIRST_PROMPTS[0]!
}
