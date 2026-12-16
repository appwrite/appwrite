import { createFileRoute, getRouteApi, notFound } from '@tanstack/react-router'
import { LayoutToggle, LibraryList, PageHeader } from '@/components/Page'
import { crates, loadIndex } from '@/lib/docs'
import { useDebug } from '@/lib/prefs'
import { share } from '@/lib/share'

const root = getRouteApi('__root__')

export const Route = createFileRoute('/categories/$category')({
  loader: async ({ params }) => {
    const index = await loadIndex()
    const category = index?.categories.find((c) => c.id === params.category)
    if (!category) throw notFound()
    return { title: category.title, description: category.description }
  },
  head: ({ loaderData, params }) => ({ meta: share({ title: loaderData?.title ?? params.category, description: loaderData?.description ?? '', image: `/og/categories/${params.category}.png`, alt: loaderData?.title }) }),
  component: CategoryPage,
})

function CategoryPage() {
  const index = root.useLoaderData()
  const { category } = Route.useParams()
  const debug = useDebug()
  const c = index?.categories.find((x) => x.id === category)
  if (!index || !c) return null
  const libs = crates(c.libraries.map((s) => index.libraries.find((l) => l.slug === s)).filter((l) => !!l), debug)
  return (
    <div className="mx-auto grid max-w-[1100px] gap-10">
      <PageHeader eyebrow="Category" title={c.title} aside={<LayoutToggle />}>
        {c.description}
      </PageHeader>
      <LibraryList libs={libs} />
    </div>
  )
}
