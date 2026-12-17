import { createFileRoute, Outlet, redirect } from '@tanstack/react-router'
import { isCloudProfile } from '@/lib/console-profiles'

function isIdentityServersIndexPath(pathname: string): boolean {
  return /\/settings\/identity-servers\/?$/.test(pathname)
}

export const Route = createFileRoute(
  '/_public/projects/$projectId/settings/identity-servers',
)({
  beforeLoad: ({ location, params }) => {
    // Identity servers (LDAP) are an Appwrite Cloud feature.
    if (!isCloudProfile()) {
      throw redirect({
        to: '/projects/$projectId/settings',
        params: { projectId: params.projectId },
        replace: true,
      })
    }
    // LDAP is the only identity server so far, so the index opens it.
    if (isIdentityServersIndexPath(location.pathname)) {
      throw redirect({
        to: '/projects/$projectId/settings/identity-servers/ldap',
        params: { projectId: params.projectId },
        replace: true,
      })
    }
  },
  component: SettingsIdentityServersLayout,
})

function SettingsIdentityServersLayout() {
  return <Outlet />
}
