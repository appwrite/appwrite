import { useState, type ReactNode } from 'react'
import { useRouterState } from '@tanstack/react-router'
import { ConsoleLayout } from '@/components/global/layout/ConsoleLayout'
import { StandaloneCommandCenterScope } from '@/components/global/providers/StandaloneCommandCenterScope'
import { DocsLeftNav } from '@/components/pages/docs/DocsLeftNav'
import {
  DocsSearchProvider,
  useDocsSearchContext,
} from '@/components/pages/docs/DocsSearchProvider'
import { MarketingScrollToTop } from '@/lib/marketing/MarketingScrollToTop'
import { isApiReferenceExplorerPath } from '@/lib/docs/references/is-api-reference-explorer-path'

type DocsMarketingSiteLayoutProps = {
  children: ReactNode
}

function DocsMarketingConsoleShell({ children }: DocsMarketingSiteLayoutProps) {
  const pathname = useRouterState({
    select: (s) => s.resolvedLocation?.pathname ?? s.location.pathname,
  })
  const isReferenceExplorer = isApiReferenceExplorerPath(pathname)
  const docsSearch = useDocsSearchContext()
  const [sidebarOpen, setSidebarOpen] = useState(false)

  return (
    <StandaloneCommandCenterScope context="account">
      <ConsoleLayout
        header={{
          marketingNav: true,
          headerTitleSuffix: 'Docs',
          centerSearch: true,
          centerSearchPlaceholder: 'Search documentation...',
          onCommandCenterOpen: docsSearch?.openDocsSearch,
        }}
        leftSidebar={{
          mobileOpen: sidebarOpen,
          onMobileClose: () => setSidebarOpen(false),
          onMenuClick: () => setSidebarOpen(true),
          content: (
            <DocsLeftNav
              mobileOpen={sidebarOpen}
              onMobileClose={() => setSidebarOpen(false)}
            />
          ),
        }}
        fixedLayout={isReferenceExplorer}
        showFooter={!isReferenceExplorer}
        footer={{
          expanded: false,
        }}
      >
        <MarketingScrollToTop />
        {children}
      </ConsoleLayout>
    </StandaloneCommandCenterScope>
  )
}

export function DocsMarketingSiteLayout({
  children,
}: DocsMarketingSiteLayoutProps) {
  return (
    <DocsSearchProvider>
      <DocsMarketingConsoleShell>{children}</DocsMarketingConsoleShell>
    </DocsSearchProvider>
  )
}
