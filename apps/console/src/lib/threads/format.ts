import { normalizeThreadPlainText } from './markdown'
import { THREADS_DISCORD_GUILD_ID } from './constants'
import type {
  DiscordAuthor,
  DiscordThread,
  ThreadMentionLookup,
} from './types'

export function sanitizeThreadContent(
  rawContent: string,
  maxLength: number = 200,
  mentionLookup?: ThreadMentionLookup,
): string {
  const cleaned = normalizeThreadPlainText(rawContent, mentionLookup).replace(
    /```(?:\w+)?\n([\s\S]*?)```|```([\s\S]*?)```/g,
    (_, withLang, withoutLang) => (withLang || withoutLang).trim(),
  )

  return cleaned.length > maxLength
    ? `${cleaned.slice(0, maxLength)}...`
    : cleaned
}

/** Public thread URL segment (matches in-app links and canonical URLs). */
export function getThreadPublicId(
  thread: Pick<DiscordThread, '$id' | 'discord_id'>,
): string {
  const discordId = thread.discord_id?.trim()
  return discordId || thread.$id
}

export function getDiscordThreadUrl(discordId: string): string {
  return `https://discord.com/channels/${THREADS_DISCORD_GUILD_ID}/${discordId}`
}

export function isThreadResolved(thread: DiscordThread): boolean {
  return (
    Boolean(thread.is_resolved) ||
    /\[(solved|resolved|closed|fixed)\]/i.test(thread.title)
  )
}

export function getAuthorDescription(author: DiscordAuthor): string {
  return (
    author.bio ??
    `${author.display_name} has posted ${author.thread_count} threads and ${author.reply_count} replies on the Appwrite Discord community.`
  )
}
