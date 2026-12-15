import { VIDEO_EMBED_UNAUTHORIZED } from '@/lib/videos/embed-player-errors'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/**
 * Full-bleed private-video state for the embed player (HTTP 401). The player
 * runs inside other people's apps, so it carries no Appwrite branding and
 * never asks for an Appwrite sign-in.
 */
export function EmbedUnauthorized({ className }: { className?: string }) {
  const t = useT()

  return (
    <div
      className={cn(
        'flex h-[100dvh] w-full items-center justify-center bg-black px-6',
        className,
      )}
    >
      <div className="flex max-w-sm flex-col items-center text-center">
        <h1 className="text-[17px] font-semibold text-white">
          {t(VIDEO_EMBED_UNAUTHORIZED.title)}
        </h1>
        <p className="mt-2 text-[14px] leading-relaxed text-white/70">
          {t(VIDEO_EMBED_UNAUTHORIZED.message)}
        </p>
      </div>
    </div>
  )
}
