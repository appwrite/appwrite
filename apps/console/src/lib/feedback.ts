/**
 * Console and docs feedback, filed as growth conversations.
 */

import { ConversationType, createConversation, GrowthError } from '@/lib/growth'
import { translate } from '@/lib/i18n/translate'

export const MAX_FEEDBACK_LENGTH = 500

const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/

const INVALID_EMAIL_MESSAGE = 'Please enter a valid email address'

function isEmail(value: string): boolean {
  return EMAIL_PATTERN.test(value.trim())
}

export type FeedbackSentiment = 'positive' | 'negative'

export interface FeedbackDraft {
  sentiment: FeedbackSentiment | null
  message: string
  /** The account email, or the one a signed-out visitor typed. */
  email: string
}

/**
 * Whether console feedback can be sent. Negative feedback needs a comment, and
 * a valid email is always needed because signed-out visitors send without a
 * session.
 */
export function isFeedbackReady(draft: FeedbackDraft): boolean {
  return (
    draft.sentiment !== null &&
    isEmail(draft.email) &&
    draft.message.length <= MAX_FEEDBACK_LENGTH &&
    (draft.sentiment !== 'negative' || draft.message.trim().length > 0)
  )
}

export interface SubmitFeedbackParams {
  message: string
  /** Where the feedback form was opened (e.g. navbar, command-center). */
  source: string
  /** Page the feedback was sent from. */
  route: string
  /**
   * The account email, or the one a signed-out visitor typed. The server reads
   * it from the session when there is one.
   */
  email: string
  name?: string
  organizationId?: string
  projectId?: string
}

/**
 * Submits general console feedback.
 *
 * @throws GrowthError when the email is invalid or the server rejects the request.
 */
export async function submitFeedback(
  params: SubmitFeedbackParams,
): Promise<void> {
  if (!isEmail(params.email)) {
    throw new GrowthError(translate(INVALID_EMAIL_MESSAGE), 400)
  }
  await createConversation({
    type: ConversationType.Feedback,
    email: params.email,
    name: params.name,
    message: params.message,
    organizationId: params.organizationId,
    projectId: params.projectId,
    attributes: {
      route: params.route,
      source: params.source,
    },
  })
}

/** What someone deletes when the Console asks them why. */
export type DeletionSubject = 'account' | 'organization'

export const MAX_DELETION_FEEDBACK_LENGTH = 2000

export interface SubmitDeletionFeedbackParams {
  subject: DeletionSubject
  message: string
  /** The account email; the server reads it from the session when there is one. */
  email: string
  name?: string
  organizationId?: string
  /** Page the feedback was sent from (route template, no IDs). */
  route: string
}

/**
 * Files deletion feedback with the Appwrite team. Call it before deleting:
 * once the account is gone there is no session to identify the sender.
 *
 * @throws GrowthError when the server rejects the request.
 */
export async function submitDeletionFeedback(
  params: SubmitDeletionFeedbackParams,
): Promise<void> {
  await createConversation({
    type: ConversationType.Feedback,
    email: params.email,
    name: params.name,
    subject: `feedback-${params.subject}-deletion`,
    message: params.message.trim(),
    organizationId: params.organizationId,
    attributes: {
      route: params.route,
      source: `${params.subject}-deletion`,
    },
  })
}

/**
 * Longest answer to one roadmap question. Three full answers stay well under
 * the 16,384 characters the conversation message accepts.
 */
export const MAX_ROADMAP_ANSWER_LENGTH = 2000

export interface RoadmapFeedbackAnswers {
  /** What in Appwrite was most useful in 2026. */
  useful: string
  /** What is missing, or harder than it should be. */
  missing: string
  /** The one thing to build or fix in 2027. */
  priority: string
}

/**
 * Headings the answers are filed under. They are read by the Appwrite team,
 * so they stay in English whatever language the form was shown in.
 */
const ROADMAP_FEEDBACK_HEADINGS: Record<keyof RoadmapFeedbackAnswers, string> =
  {
    useful: 'Most useful in 2026',
    missing: 'Missing or harder than it should be',
    priority: 'One thing to build or fix in 2027',
  }

/**
 * Whether roadmap feedback can be sent: every question is optional, but at
 * least one needs an answer.
 */
export function isRoadmapFeedbackReady(
  answers: RoadmapFeedbackAnswers,
): boolean {
  const values = Object.values(answers)
  return (
    values.some((value) => value.trim().length > 0) &&
    values.every((value) => value.length <= MAX_ROADMAP_ANSWER_LENGTH)
  )
}

/** The answers as one message, with skipped questions marked as such. */
export function formatRoadmapFeedbackMessage(
  answers: RoadmapFeedbackAnswers,
): string {
  const sections = (
    Object.keys(ROADMAP_FEEDBACK_HEADINGS) as (keyof RoadmapFeedbackAnswers)[]
  ).map(
    (question) =>
      `${ROADMAP_FEEDBACK_HEADINGS[question]}:\n${answers[question].trim() || 'No answer'}`,
  )
  return ['[2027 roadmap feedback]', ...sections].join('\n\n')
}

export interface SubmitRoadmapFeedbackParams {
  answers: RoadmapFeedbackAnswers
  /** The account email; the server reads it from the session when there is one. */
  email: string
  name?: string
  /** The Pro organization that put the account in the audience. */
  organizationId?: string
  /** Page the feedback was sent from. */
  route: string
}

/**
 * Files answers to the 2027 roadmap questions with the Appwrite team. The
 * subject keeps them apart from general console feedback.
 *
 * @throws GrowthError when the server rejects the request.
 */
export async function submitRoadmapFeedback(
  params: SubmitRoadmapFeedbackParams,
): Promise<void> {
  await createConversation({
    type: ConversationType.Feedback,
    email: params.email,
    name: params.name,
    subject: 'feedback-roadmap-2027',
    message: formatRoadmapFeedbackMessage(params.answers),
    organizationId: params.organizationId,
    attributes: {
      route: params.route,
      source: 'roadmap-2027',
    },
  })
}

export type DocsFeedbackType = 'positive' | 'negative'

export interface SubmitDocsFeedbackParams {
  type: DocsFeedbackType
  route: string
  comment: string
  email: string
}

/**
 * Submits a docs page rating.
 *
 * @throws GrowthError when the server rejects the request.
 */
export async function submitDocsFeedback(
  params: SubmitDocsFeedbackParams,
): Promise<void> {
  await createConversation({
    type: ConversationType.Docs,
    email: params.email,
    message: params.comment,
    attributes: {
      rating: params.type,
      route: params.route,
    },
  })
}
