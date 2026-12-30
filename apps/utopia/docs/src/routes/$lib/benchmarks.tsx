import { createFileRoute, redirect } from '@tanstack/react-router'

// A library's benchmarks against PHP are on its vs PHP page.
export const Route = createFileRoute('/$lib/benchmarks')({
  beforeLoad: ({ params }) => {
    throw redirect({ to: '/vs-php/$lib', params: { lib: params.lib } })
  },
})
