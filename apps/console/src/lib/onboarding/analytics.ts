/**
 * Onboarding analytics: one event per moment, so each reads on its own in
 * Plausible and Appwrite Analytics instead of hiding behind a generic
 * "option selected". The flow adds `step` (where it fired) and `preview`
 * (a debug simulation) to every event; the props below are the rest.
 */

import type { AnalyticsProps } from '@/lib/analytics'

export const ONBOARDING_EVENTS = {
  /** The flow opened. */
  opened: 'Onboarding Opened',
  /** A step was shown. */
  stepViewed: 'Onboarding Step Viewed',
  /** An optional step was skipped. */
  stepSkipped: 'Onboarding Step Skipped',
  /** `action`: github, discord, x, linkedin, youtube. */
  communityOpened: 'Onboarding Community Opened',
  /** `reward`, `credits` (dollars). Only new claims, not ones held before. */
  creditsClaimed: 'Onboarding Credits Claimed',
  /** `source`, `withPrompt` (they shared the prompt or detail). */
  sourceSelected: 'Onboarding Source Selected',
  /** `audience`: who they build for. */
  audienceSelected: 'Onboarding Audience Selected',
  /** `building`: one event per kind of product picked. */
  buildingSelected: 'Onboarding Building Selected',
  /** `region`. */
  projectCreated: 'Onboarding Project Created',
  projectCreationFailed: 'Onboarding Project Creation Failed',
  /** An existing project was picked instead of creating one. */
  projectSelected: 'Onboarding Project Selected',
  /** `path`: agent or sdk. */
  pathSelected: 'Onboarding Path Selected',
  /** `client`: the MCP client tab picked. */
  mcpClientSelected: 'Onboarding MCP Client Selected',
  /** `client`: its one-click install was opened. */
  mcpInstallOpened: 'Onboarding MCP Install Opened',
  /** `prompt`: the first prompt picked. */
  promptSelected: 'Onboarding Prompt Selected',
  /** `platform`: the framework picked in the prompt, or `other`. */
  promptPlatformSelected: 'Onboarding Prompt Platform Selected',
  /** The account authorized an MCP client while the flow was open. */
  agentConnected: 'Onboarding Agent Connected',
  /** `sdk`: the platform or language picked. */
  sdkSelected: 'Onboarding SDK Selected',
  apiKeyCreated: 'Onboarding API Key Created',
  /** `path`, `sdk`, `source`, `audience`. */
  completed: 'Onboarding Completed',
} as const

export type OnboardingEvent =
  (typeof ONBOARDING_EVENTS)[keyof typeof ONBOARDING_EVENTS]

export type OnboardingTrack = (
  event: OnboardingEvent,
  props?: AnalyticsProps,
) => void
