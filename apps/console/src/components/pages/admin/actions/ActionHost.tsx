import { Fragment, type ReactNode } from 'react'
import { useParams } from '@tanstack/react-router'
import { useAdminSearch } from '../_components/use-admin-search'
import { AccountAction, AccountsAction, VerificationAction } from './AccountActions'
import { CancelInvoiceAction, CreditAction, PlanAction, RefundAction } from './BillingActions'
import {
  BlockAllAction,
  idList,
  namesBlockList,
  OrganizationStatusAction,
  ResourceBlockAction,
  ResourceUnblockAction,
  UserStatusAction,
  type ActionTarget,
} from './BlockActions'
import { MemberAction, MemberRolesAction } from './MemberActions'
import { NotificationAction } from './NotificationAction'
import { AggregateAction, CacheAction, RoleAction, StaffAction } from './PlatformActions'
import { RuleAction } from './RuleAction'
import { ThreatAction } from './ThreatAction'

/**
 * Opens the action named in the URL (`?action=`) for the page's entity. On a
 * user page `block` blocks the user, on an organization page the
 * organization, and anywhere else a project or its resources. A `block` link
 * that lists `organizations`, `projects` or `users` opens Block all on any page,
 * and a `password` or `sessions` link that lists `users` covers them all.
 */
export function AdminActionHost() {
  const { search, closeAction } = useAdminSearch()
  const params = useParams({ strict: false }) as {
    userId?: string
    organizationId?: string
    projectId?: string
  }

  if (!search.action) return null

  const target: ActionTarget = {
    // A row on the Staff page names its user in the URL (`?userId=`).
    userId: params.userId ?? search.userId,
    // A row action names its project in the URL (`?projectId=`).
    projectId: params.projectId ?? search.projectId,
    organizationId: params.organizationId ?? search.organizationId,
  }
  const props = {
    search,
    target,
    onClose: closeAction,
  }
  // A new action remounts its dialog, so no field carries over.
  return <Fragment key={search.action}>{actionDialog()}</Fragment>

  function actionDialog(): ReactNode {
    const onUser = !!params.userId
    // A project named in the URL wins: a project row on an organization page
    // opens `block` for that project, not for the organization.
    const onOrganization = !!params.organizationId && !search.projectId

    switch (search.action) {
      case 'block':
        if (namesBlockList(search))
          return <BlockAllAction search={search} page={params} onClose={closeAction} />
        if (onUser) return <UserStatusAction {...props} status={false} />
        if (onOrganization)
          return <OrganizationStatusAction {...props} status={false} />
        return <ResourceBlockAction {...props} />
      case 'unblock':
        if (onUser) return <UserStatusAction {...props} status />
        if (onOrganization)
          return <OrganizationStatusAction {...props} status />
        return <ResourceUnblockAction {...props} />
      case 'threat':
        return <ThreatAction {...props} />
      case 'credit':
        return <CreditAction {...props} />
      case 'plan':
        return <PlanAction {...props} />
      case 'refund':
        return <RefundAction {...props} />
      case 'cancel':
        return <CancelInvoiceAction {...props} />
      case 'cache':
        return <CacheAction {...props} />
      case 'aggregate':
        return <AggregateAction {...props} />
      case 'admin':
      case 'impersonator':
        return <RoleAction {...props} role={search.action} />
      case 'staff':
        return <StaffAction {...props} />
      case 'member':
        return <MemberAction {...props} />
      case 'roles':
        return <MemberRolesAction {...props} />
      case 'notification':
        return <NotificationAction {...props} />
      case 'password':
      case 'sessions':
        if (search.users)
          return (
            <AccountsAction
              search={search}
              action={search.action}
              userIds={idList(params.userId, search.users)}
              onClose={closeAction}
            />
          )
        return <AccountAction {...props} action={search.action} />
      case 'mfa':
        return <AccountAction {...props} action={search.action} />
      case 'verification':
        return <VerificationAction {...props} />
      case 'rule':
        return <RuleAction search={search} onClose={closeAction} />
      default:
        return null
    }
  }
}
