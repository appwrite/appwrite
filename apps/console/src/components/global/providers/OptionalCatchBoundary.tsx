import { CatchBoundary } from '@tanstack/react-router'
import { reportRouterCaughtError } from '@/lib/sentry/report-error'

const Nothing = () => null

/**
 * For parts the page works without, such as toasts and promo banners. When one
 * fails, usually because its script did not load, it renders nothing and the
 * page stays. Without this the error replaces the whole page.
 */
export function OptionalCatchBoundary({
  name,
  children,
}: {
  name: string
  children: React.ReactNode
}) {
  return (
    <CatchBoundary
      getResetKey={() => name}
      errorComponent={Nothing}
      onCatch={(error, errorInfo) => {
        reportRouterCaughtError(error, errorInfo, {
          source: `optional-${name}`,
        })
      }}
    >
      {children}
    </CatchBoundary>
  )
}
