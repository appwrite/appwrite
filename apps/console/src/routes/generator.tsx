import { markConsoleShell } from '@/styles/console-shell'
import { createFileRoute, redirect } from '@tanstack/react-router'
import { GeneratorLayout } from '@/components/pages/generator/GeneratorLayout'
import { getActiveProfileFeatures } from '@/lib/console-profiles'
import { pageTitle } from '@/lib/utils/page-title'

export const Route = createFileRoute('/generator')({
  ssr: true,
  head: () => ({
    meta: [
      { title: pageTitle('Generator') },
      {
        name: 'description',
        content:
          'Internal generator for Appwrite marketing assets, Open Graph images, and diagrams.',
      },
      { name: 'robots', content: 'noindex, nofollow' },
    ],
  }),
  loader: async () => {
    markConsoleShell()
    if (typeof window === 'undefined') return
    if (!getActiveProfileFeatures().marketing) {
      throw redirect({ to: '/', replace: true })
    }
  },
  component: GeneratorLayout,
})
