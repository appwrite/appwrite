/** Actions a role holds in the permissions editor. */
export type PermissionActions = {
  create: boolean
  read: boolean
  update: boolean
  delete: boolean
  write: boolean
  execute: boolean
}

export type PermissionNotice = {
  /**
   * `caution`: people the project does not control can change data.
   * `public`: open without an account, which is often the goal.
   */
  level: 'caution' | 'public'
  /** What the role can do. Kept short to fit on one line. Translate at the render site. */
  message: string
  /** When that is fine, and how to limit it. Translate at the render site. */
  guidance: string
}

/** Roles that need no account. */
const PUBLIC_ROLES = ['any', 'guests']

/** Roles anyone gets by signing up. */
const ACCOUNT_ROLES = ['users', 'users/verified', 'users/unverified']

/**
 * What to point out about a role's access, or null when there is nothing to.
 * Only the widest access is described: a role that can delete and read gets
 * the message about deleting.
 */
export function getPermissionNotice(
  role: string,
  actions: PermissionActions,
): PermissionNotice | null {
  const canCreate = actions.create || actions.write
  const canUpdate = actions.update || actions.write
  const canDelete = actions.delete || actions.write

  if (PUBLIC_ROLES.includes(role)) {
    if (canUpdate || canDelete) {
      return {
        level: 'caution',
        message:
          canUpdate && canDelete
            ? 'Anyone can update and delete'
            : canUpdate
              ? 'Anyone can update'
              : 'Anyone can delete',
        guidance:
          'No account is needed. This works for open, shared data, such as a public demo. To limit it, give access to specific users or teams instead.',
      }
    }
    if (canCreate) {
      return {
        level: 'caution',
        message: 'Anyone can create',
        guidance:
          'No account is needed. This works for public forms and uploads. Expect some spam, and keep an eye on your usage.',
      }
    }
    if (actions.read) {
      return {
        level: 'public',
        message: 'Anyone can read',
        guidance:
          'No account is needed. This works for public content, such as posts and images. Avoid it for personal or private data.',
      }
    }
    if (actions.execute) {
      return {
        level: 'public',
        message: 'Anyone can execute',
        guidance:
          "No account is needed. Requests to the function's domain rely on this. To limit who can run it, check each request inside the function.",
      }
    }
    return null
  }

  if (ACCOUNT_ROLES.includes(role) && (canUpdate || canDelete)) {
    return {
      level: 'caution',
      message:
        canUpdate && canDelete
          ? 'Users can update and delete'
          : canUpdate
            ? 'Users can update'
            : 'Users can delete',
      guidance:
        'This includes people who sign up later, and covers data that other users created. To limit it, give access to specific users or teams instead.',
    }
  }

  return null
}
