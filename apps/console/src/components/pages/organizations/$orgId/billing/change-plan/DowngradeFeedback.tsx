/** Below this, or a single word, the comment is too vague to act on. */
const MIN_DETAIL_LENGTH = 10

export interface DowngradeFeedbackDraft {
  message: string
  /** Likelihood to recommend Appwrite, 1 to 5. Optional. */
  score: number | null
}

/** Whether a comment is too short to act on. A nudge, never a block. */
export function isVagueFeedback(message: string): boolean {
  const text = message.trim()
  if (text.length === 0) return false
  if (text.length < MIN_DETAIL_LENGTH) return true
  // Segmenter, not spaces: Japanese and Chinese have none between words.
  let words = 0
  for (const { isWordLike } of new Intl.Segmenter(undefined, {
    granularity: 'word',
  }).segment(text)) {
    if (isWordLike && ++words > 1) return false
  }
  return true
}
