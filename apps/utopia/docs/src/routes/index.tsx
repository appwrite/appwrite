import { createFileRoute, getRouteApi } from '@tanstack/react-router'
import { useMemo } from 'react'
import { Hero } from '@/components/Hero'
import { plan } from '@/components/Factory'
import { Catalog, filtersFrom, type Filters } from '@/components/Catalog'
import { APPWRITE, crates, loadGraph } from '@/lib/docs'
import { useDebug } from '@/lib/prefs'

const root = getRouteApi('__root__')

export const Route = createFileRoute('/')({
  validateSearch: filtersFrom,
  loader: () => loadGraph(),
  component: Home,
})

/** The home page: the hero, then every library, as the Libraries page lists them. */
function Home() {
  const index = root.useLoaderData()
  const filters = Route.useSearch()
  const navigate = Route.useNavigate()
  const graph = Route.useLoaderData()
  const debug = useDebug()
  // The factory drawing: Appwrite's parts, built from the libraries with a crate (the debug-only ones while debug is open).
  const factory = useMemo(() => {
    const components = graph?.nodes.find((n) => n.id === APPWRITE)?.components
    return components && index ? plan(components, new Set(crates(index.libraries, debug).map((l) => l.slug))) : null
  }, [graph, index, debug])
  if (!index) {
    return (
      <div className="max-w-2xl border border-border bg-card p-5">
        <h1 className="text-3xl">No documentation yet</h1>
        <p className="mt-2 text-muted-foreground">
          Run <code className="font-mono">bun run generate</code> in <code className="font-mono">apps/utopia/docs</code>, then reload.
        </p>
      </div>
    )
  }
  const set = (patch: Filters) => navigate({ search: (s) => ({ ...s, ...patch }), replace: true, resetScroll: false })
  return (
    <div className="mx-auto grid max-w-[1100px] gap-10">
      <Hero index={index} factory={factory} />
      <Catalog index={index} filters={filters} set={set} />
    </div>
  )
}
