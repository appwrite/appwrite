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
   * `{projectName}` is replaced after translation; `{analytics}` and
   * `{videos}` take the sentences below when those products are on.
   */
  template: string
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
 * our own project names). Each names the Appwrite products it uses, deploys a
 * Function, and ends live on Appwrite Sites.
 */
export const ONBOARDING_FIRST_PROMPTS: OnboardingFirstPrompt[] = [
  {
    id: 'task-board',
    label: 'Task board',
    template:
      'Build a team task board in my Appwrite project "{projectName}", using only Appwrite for the backend and hosting: Appwrite Auth for email sign-up and login, Appwrite Teams to invite teammates, an Appwrite Databases table for tasks with To do, Doing, and Done columns, Appwrite Realtime so changes show up for everyone instantly, Appwrite Storage for file attachments, and an Appwrite Function that runs every night to archive tasks finished more than a week ago.{analytics} Deploy it on Appwrite Sites and send me the live URL.',
    analytics: 'Track visits, sign-ups, and new tasks with Appwrite Analytics.',
    building: ['internal', 'saas', 'web'],
  },
  {
    id: 'photo-feed',
    label: 'Photo feed',
    template:
      'Build a photo sharing app in my Appwrite project "{projectName}", using only Appwrite for the backend and hosting: Appwrite Auth for email sign-up and login, Appwrite Storage for photo uploads with resized previews, Appwrite Databases tables for posts and likes, Appwrite Realtime so new posts and likes appear instantly, and an Appwrite Function that runs every hour to rank trending posts by recent likes.{videos}{analytics} Deploy it on Appwrite Sites and send me the live URL.',
    analytics:
      'Track visits, sign-ups, posts, and likes with Appwrite Analytics.',
    videos: 'Let people post short videos too, streamed with Appwrite Videos.',
    building: ['social', 'mobile'],
  },
  {
    id: 'team-chat',
    label: 'Team chat',
    template:
      'Build a team chat app in my Appwrite project "{projectName}", using only Appwrite for the backend and hosting: Appwrite Auth for email sign-up and login, Appwrite Databases tables for channels and messages, Appwrite Realtime so messages arrive instantly, Appwrite Presences to show who is online and who is typing, Appwrite Storage for image attachments, and an Appwrite Function that posts a welcome message when someone joins a channel.{analytics} Deploy it on Appwrite Sites and send me the live URL.',
    analytics:
      'Track visits, sign-ups, and messages sent with Appwrite Analytics.',
    building: [],
  },
  {
    id: 'file-sharing',
    label: 'File sharing',
    template:
      'Build a file sharing app in my Appwrite project "{projectName}", using only Appwrite for the backend and hosting: Appwrite Auth for email sign-up and login, Appwrite Storage for uploads with file previews, Appwrite Databases tables for folders and shares, share links that expire using Appwrite Storage file tokens, and an Appwrite Function that runs every night to remove expired shares.{analytics} Deploy it on Appwrite Sites and send me the live URL.',
    analytics:
      'Track visits, sign-ups, uploads, and shares with Appwrite Analytics.',
    building: ['backend'],
  },
  {
    id: 'blog',
    label: 'Blog',
    template:
      'Build a blog in my Appwrite project "{projectName}", using only Appwrite for the backend and hosting: Appwrite Auth so authors can sign up and log in, an Appwrite Databases table for posts with drafts and a publish date, Appwrite Storage for cover images with resized previews, and an Appwrite Function that runs every few minutes to publish scheduled posts on time.{analytics} Deploy it on Appwrite Sites with server-side rendering and send me the live URL.',
    analytics:
      'Track visits, post reads, and sign-ups with Appwrite Analytics.',
    building: ['website'],
  },
  {
    id: 'listings',
    label: 'Listings',
    template:
      'Build a listings marketplace in my Appwrite project "{projectName}", using only Appwrite for the backend and hosting: an Appwrite Databases table for listings with search and filters by price and location, Appwrite Storage for listing photos with resized previews, Appwrite Auth so people can sign up and save favorites, and an Appwrite Function that seeds 20 sample listings so the app is not empty.{analytics} Deploy it on Appwrite Sites and send me the live URL.',
    analytics:
      'Track visits, listing views, and favorites with Appwrite Analytics.',
    building: ['ecommerce'],
  },
]

/**
 * A first prompt for the project, with the optional sentences in place when
 * their products are available, or left out.
 */
export function fillOnboardingPrompt(
  template: string,
  projectName: string,
  sentences: { analytics?: string | null; videos?: string | null } = {},
): string {
  return template
    .replaceAll('{projectName}', projectName)
    .replaceAll('{videos}', sentences.videos ? ` ${sentences.videos}` : '')
    .replaceAll(
      '{analytics}',
      sentences.analytics ? ` ${sentences.analytics}` : '',
    )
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
