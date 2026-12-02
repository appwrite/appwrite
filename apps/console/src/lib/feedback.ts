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

/** Why someone deletes their account or an organization. Fixed values, safe for analytics. */
export const DELETION_REASONS = [
  'switching',
  'missing-features',
  'too-expensive',
  'hard-to-use',
  'reliability',
  'no-longer-needed',
  'other',
] as const

export type DeletionReason = (typeof DELETION_REASONS)[number]

/** English labels: rendered through `t()` and sent to the team as written here. */
export const DELETION_REASON_LABELS: Record<DeletionReason, string> = {
  switching: "I'm moving to another service",
  'missing-features': "It's missing features I need",
  'too-expensive': "It's too expensive",
  'hard-to-use': "It's hard to use",
  reliability: 'Performance or reliability problems',
  'no-longer-needed': "I don't need it anymore",
  other: 'Something else',
}

/** A question that fits each reason, shown as the comment placeholder. */
export const DELETION_REASON_PROMPTS: Record<DeletionReason, string> = {
  switching: 'Which service are you moving to, and why?',
  'missing-features': 'Which features do you need?',
  'too-expensive': 'What would a fair price look like for you?',
  'hard-to-use': 'What was hard to use?',
  reliability: 'What problems did you run into?',
  'no-longer-needed': 'What did you use Appwrite for?',
  other: 'Tell us what happened.',
}

export const MIN_DELETION_FEEDBACK_LENGTH = 10
export const MAX_DELETION_FEEDBACK_LENGTH = 2000

export interface DeletionFeedbackDraft {
  reason: DeletionReason | null
  message: string
}

/** A reason and a short comment are required before anything is deleted. */
export function isDeletionFeedbackReady(draft: DeletionFeedbackDraft): boolean {
  const length = draft.message.trim().length
  return (
    draft.reason !== null &&
    length >= MIN_DELETION_FEEDBACK_LENGTH &&
    length <= MAX_DELETION_FEEDBACK_LENGTH
  )
}

export interface SubmitDeletionFeedbackParams {
  subject: DeletionSubject
  reason: DeletionReason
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
    message: `Reason: ${DELETION_REASON_LABELS[params.reason]}\n\n${params.message.trim()}`,
    organizationId: params.organizationId,
    attributes: {
      route: params.route,
      source: `${params.subject}-deletion`,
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
