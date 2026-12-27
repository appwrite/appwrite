import { createFileRoute, redirect } from '@tanstack/react-router'

// The benchmarks against PHP are on the vs PHP page.
export const Route = createFileRoute('/benchmarks')({
  beforeLoad: () => {
    throw redirect({ to: '/vs-php', hash: 'performance' })
  },
})
