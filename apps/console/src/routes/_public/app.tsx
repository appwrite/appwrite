import { createFileRoute, redirect } from '@tanstack/react-router'
import { CONSOLE_ENTRY_PATH } from '@/lib/root-guest-redirect'

/** Legacy `/app` entry: permanent client redirect to the Console entry. */
export const Route = createFileRoute('/_public/app')({
  ssr: false,
  loader: ({ location }) => {
    throw redirect({
      to: CONSOLE_ENTRY_PATH,
      replace: true,
      search: location.search,
    })
  },
  component: () => null,
})
