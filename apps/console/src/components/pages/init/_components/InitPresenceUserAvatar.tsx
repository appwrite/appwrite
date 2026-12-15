import {
  InitialsAvatar,
  PhotoAvatar,
} from '@/components/global/shared/Avatar'
import type { AvatarSize } from '@/components/global/shared/InitialsAvatar'
import type { LaunchEventOnlineUser } from '@/lib/init/types'

type InitPresenceUserAvatarProps = {
  user: LaunchEventOnlineUser
  displayName: string
  isSelf?: boolean
  identityVisible?: boolean
  size?: AvatarSize
  className?: string
}

export function shouldShowInitPresenceUserPhoto(
  user: LaunchEventOnlineUser,
  options?: { isSelf?: boolean; identityVisible?: boolean },
): boolean {
  if (options?.isSelf) {
    return Boolean(options.identityVisible)
  }
  return !user.identityHidden
}

export function InitPresenceUserAvatar({
  user,
  displayName,
  isSelf = false,
  identityVisible = true,
  size = 'sm',
  className,
}: InitPresenceUserAvatarProps) {
  const showPhoto = shouldShowInitPresenceUserPhoto(user, { isSelf, identityVisible })

  if (!showPhoto) {
    return (
      <InitialsAvatar
        name={isSelf ? displayName : user.name}
        size={size}
        className={className}
      />
    )
  }

  const photoUserId = user.ownerId ?? user.id
  return (
    <PhotoAvatar
      userId={photoUserId}
      name={displayName}
      isCurrentUser={isSelf}
      size={size}
      className={className}
    />
  )
}
