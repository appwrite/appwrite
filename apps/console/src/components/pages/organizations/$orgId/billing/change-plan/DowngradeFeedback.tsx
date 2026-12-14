/** Below this, the comment is too vague to act on. */
const MIN_DETAIL_LENGTH = 10

export interface DowngradeFeedbackDraft {
  message: string
  /** Likelihood to recommend Appwrite, 1 to 5. Optional. */
  score: number | null
}

/** Whether a comment is too short to act on. A nudge, never a block. */
export function isVagueFeedback(message: string): boolean {
  const text = message.trim()
  return text.length > 0 && text.length < MIN_DETAIL_LENGTH
}
