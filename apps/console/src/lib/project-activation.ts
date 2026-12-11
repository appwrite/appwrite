import type { Models } from '@appwrite.io/console'
import {
  DEFAULT_ONBOARDING_PROMPT_PLATFORM,
  fillOnboardingPrompt,
  getOnboardingPromptLaunch,
  ONBOARDING_PROMPT_PLATFORMS,
  pickOnboardingFirstPrompt,
} from '@/lib/onboarding/connect'

/**
 * Project activation: a project is activated once it receives its first
 * non-Console API request. Cloud stamps `project.firstAccessedAt` on that
 * request (admin-mode Console traffic never sets it); self-hosted never does.
 *
 * The activation bar offers two ways in, both of which reach the project as
 * real API traffic: the official SDK (the Connect dialog's SDK tab), or
 * Appwrite MCP (its MCP tab, or a first prompt once an agent is connected).
 * An SDK's first `client.ping()` also emits the realtime event
 * `projects.<projectId>.ping`, which flips the bar instantly.
 */
export function isProjectActivated(
  project: Pick<Models.Project, 'firstAccessedAt'> | null | undefined,
): boolean {
  const value = project?.firstAccessedAt
  return typeof value === 'string' && value.trim() !== ''
}

/**
 * What made the first request, as far as the project document tells: an SDK
 * ping (`pingCount`), Appwrite MCP (`mcpAccessedAt`), or another request.
 */
export type ProjectActivationSource = 'sdk' | 'mcp' | 'request'

export function getProjectActivationSource(
  project:
    | Partial<
        Pick<Models.Project, 'firstAccessedAt' | 'mcpAccessedAt' | 'pingCount'>
      >
    | null
    | undefined,
): ProjectActivationSource | null {
  if (!isProjectActivated(project)) return null
  if ((project?.pingCount ?? 0) > 0) return 'sdk'
  const mcpAccessedAt = project?.mcpAccessedAt
  if (typeof mcpAccessedAt === 'string' && mcpAccessedAt.trim() !== '') {
    return 'mcp'
  }
  return 'request'
}

/**
 * The onboarding flow's first prompt, for an account whose coding agent is
 * already connected to Appwrite MCP: the idea that fits what they said they
 * build (else the task board), on the onboarding's default web platform, so
 * the agent builds a whole app in the project and puts it live.
 */
export function buildProjectFirstPrompt(options: {
  projectName: string
  /** Onboarding "What are you building?" answers, in the order picked. */
  building: readonly string[]
  /** Analytics and Videos join the prompt once they are available. */
  analytics: boolean
  videos: boolean
  /** Translates each sentence before the project name goes in. */
  translate?: (text: string) => string
}): string {
  const { projectName, building, analytics, videos } = options
  const t = options.translate ?? ((text: string) => text)
  const idea = pickOnboardingFirstPrompt(building)
  const platform =
    ONBOARDING_PROMPT_PLATFORMS.find(
      (item) => item.id === DEFAULT_ONBOARDING_PROMPT_PLATFORM,
    ) ?? ONBOARDING_PROMPT_PLATFORMS[0]!

  return fillOnboardingPrompt(t(idea.template), projectName, {
    platform: t(platform.phrase).replace('{framework}', platform.label),
    launch: t(getOnboardingPromptLaunch(idea, platform.kind)),
    analytics: analytics ? t(idea.analytics) : null,
    videos: videos && idea.videos ? t(idea.videos) : null,
  })
}

/** How long a project has waited for its first request, for analytics. */
export type ProjectAgeBucket = 'under-1h' | 'under-1d' | 'under-7d' | 'over-7d'

export function getProjectAgeBucket(
  createdAt: string,
  now: number = Date.now(),
): ProjectAgeBucket {
  const age = now - new Date(createdAt).getTime()
  const hour = 60 * 60 * 1000
  if (!(age >= 0) || age < hour) return 'under-1h'
  if (age < 24 * hour) return 'under-1d'
  if (age < 7 * 24 * hour) return 'under-7d'
  return 'over-7d'
}

export function projectPingRealtimeEvent(projectId: string): string {
  return `projects.${projectId}.ping`
}

/** How long "Hide for 24 hours" keeps the bar away for one project. */
export const PROJECT_ACTIVATION_SNOOZE_MS = 24 * 60 * 60 * 1000

const SNOOZE_KEY_PREFIX = 'console.projectActivation.snoozedUntil.'

export function isProjectActivationSnoozed(
  projectId: string,
  now: number = Date.now(),
): boolean {
  if (typeof window === 'undefined') return false
  try {
    const until = Number(
      window.localStorage.getItem(`${SNOOZE_KEY_PREFIX}${projectId}`),
    )
    return Number.isFinite(until) && until > now
  } catch {
    return false
  }
}

export function snoozeProjectActivation(
  projectId: string,
  now: number = Date.now(),
): void {
  if (typeof window === 'undefined') return
  try {
    window.localStorage.setItem(
      `${SNOOZE_KEY_PREFIX}${projectId}`,
      String(now + PROJECT_ACTIVATION_SNOOZE_MS),
    )
  } catch {
    // Private mode or full storage: the bar just comes back on reload.
  }
}
