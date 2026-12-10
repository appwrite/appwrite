import '@/styles/console.css'
import { useEffect } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { useRouterState } from '@tanstack/react-router'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { isMarketingPage } from '@/lib/marketing/is-marketing-page'
import { consoleProjectScopesQueryOptions } from '@/lib/react-query/hooks/console-project-scopes'
import { AgentChatRuntime } from '@/components/global/providers/AgentChatRuntime'
import { CommunitySupportPromptProvider } from '@/components/global/providers/CommunitySupportPromptProvider'
import { GithubStarPromptProvider } from '@/components/global/providers/GithubStarPromptProvider'
import { SentryContextSync } from '@/components/global/providers/SentryContext'
import { UploadWarning } from '@/components/global/providers/UploadWarning'
import { GlobalUploadProgress } from '@/components/global/shared/GlobalUploadProgress'
import { PasswordBreachCurtain } from '@/components/global/shared/PasswordBreachCurtain'

function isProjectRoute(pathname: string) {
  const parts = pathname.split('/').filter(Boolean)
  return parts[0] === 'projects' && parts.length >= 2
}

function RootConsoleScopesPrefetch() {
  const queryClient = useQueryClient()
  const pathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })

  useEffect(() => {
    if (typeof window === 'undefined') return
    if (isMarketingPage({ pathname })) return
    void queryClient
      .prefetchQuery(consoleProjectScopesQueryOptions())
      .catch(() => {})
  }, [pathname, queryClient])

  return null
}

function RootUploadProgress() {
  const pathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })
  if (isProjectRoute(pathname)) return null
  return <GlobalUploadProgress />
}

/**
 * Console-only runtime mounts loaded lazily outside marketing/blog/docs pages
 * so guest visits never pay for Console providers, prompts, upload monitors,
 * or Agent chat controller state.
 */
export function ConsoleRootMounts() {
  const { features } = useConsoleProfile()

  return (
    <>
      {features.agent ? <AgentChatRuntime /> : null}
      <SentryContextSync />
      <RootConsoleScopesPrefetch />
      <UploadWarning />
      <RootUploadProgress />
      <CommunitySupportPromptProvider />
      <GithubStarPromptProvider />
      <PasswordBreachCurtain />
    </>
  )
}
