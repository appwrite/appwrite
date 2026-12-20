import { createFileRoute } from '@tanstack/react-router'
import { z } from 'zod'
import { View } from '@/components/pages/projects/$projectId/databases/View'
import {
  consoleDatabasesQueryOptions,
  dedicatedDatabasesQueryOptions,
  productDatabasesQueryOptions,
  projectQueryOptions,
  organizationPlanQueryOptions,
} from '@/lib/react-query/hooks'
import { getActiveProfileFeatures, isCloudProfile } from '@/lib/console-profiles'
import { projectSupportsDedicatedDatabaseCompute } from '@/lib/databases/dedicated-database-regions'
import { planSupportsDedicatedDatabases } from '@/lib/databases/dedicated-database-plan'
import { DatabaseType } from '@/lib/databases/database-type'
import {
  GRID_DEFAULT_PAGE_SIZE,
  ROWS_DEFAULT_PAGE_SIZE,
} from '@/lib/react-query/hooks/constants'
import { listSearchSchema } from '@/lib/table-filters/search-schema'
import { parseListSearch } from '@/lib/table-filters/url'
import {
  getDatabasesFilterQueries,
  omitDatabaseTypeFilters,
} from '@/lib/table-filters'
import { pageTitle } from '@/lib/utils/page-title'

const DEFAULT_PAGE = 1

const databasesSearchSchema = listSearchSchema.extend({
  create: z.string().optional().catch(undefined),
})

export const Route = createFileRoute('/_public/projects/$projectId/databases/')(
  {
    head: () => ({ meta: [{ title: pageTitle('Databases') }] }),
    validateSearch: databasesSearchSchema,
    loaderDeps: ({ search }) => search,
    loader: async ({ params, context, deps: routeSearch }) => {
      if (typeof window === 'undefined') return

      const { projectId } = params
      const { queryClient } = context
      if (!projectId) return

      const {
        search,
        page,
        limit,
        filterMap,
      } = parseListSearch(routeSearch, {
        page: DEFAULT_PAGE,
        limit: GRID_DEFAULT_PAGE_SIZE,
      })
      const filterQueries = getDatabasesFilterQueries(filterMap)
      const tablesDbFilterMap = omitDatabaseTypeFilters(filterMap)
      const tablesDbFilterQueries =
        tablesDbFilterMap.size > 0
          ? Array.from(tablesDbFilterMap.values())
          : undefined

      const projectData = await queryClient.ensureQueryData(
        projectQueryOptions(projectId),
      )
      const organizationPlan = projectData?.teamId
        ? await queryClient
            .ensureQueryData(organizationPlanQueryOptions(projectData.teamId))
            .catch(() => null)
        : null

      const profileFeatures = getActiveProfileFeatures()
      const supportsDedicatedDatabaseCompute =
        projectSupportsDedicatedDatabaseCompute(projectData?.region) &&
        planSupportsDedicatedDatabases(organizationPlan) === true
      const shouldPrefetchNativeDatabases =
        supportsDedicatedDatabaseCompute &&
        (isCloudProfile() || profileFeatures.nativeDbsMongo)

      await Promise.all([
        // TablesDB product section (cloud only). Self-hosted All Databases
        // already lists via TablesDB through consoleDatabasesQueryOptions.
        isCloudProfile()
          ? queryClient.ensureQueryData(
              productDatabasesQueryOptions(
                projectId,
                DatabaseType.Tablesdb,
                0,
                GRID_DEFAULT_PAGE_SIZE,
                search ?? undefined,
                tablesDbFilterQueries,
              ),
            )
          : Promise.resolve(),
        // Unfiltered unified list total (includes native Postgres/MySQL)
        queryClient.ensureQueryData(
          consoleDatabasesQueryOptions(
            projectId,
            0,
            ROWS_DEFAULT_PAGE_SIZE,
            undefined,
            undefined,
          ),
        ),
        isCloudProfile() && supportsDedicatedDatabaseCompute
          ? queryClient.ensureQueryData(
              productDatabasesQueryOptions(
                projectId,
                DatabaseType.Documentsdb,
                0,
                GRID_DEFAULT_PAGE_SIZE,
              ),
            )
          : Promise.resolve(),
        isCloudProfile() && supportsDedicatedDatabaseCompute
          ? queryClient.ensureQueryData(
              productDatabasesQueryOptions(
                projectId,
                DatabaseType.Vectorsdb,
                0,
                GRID_DEFAULT_PAGE_SIZE,
              ),
            )
          : Promise.resolve(),
        shouldPrefetchNativeDatabases
          ? queryClient.ensureQueryData(
              dedicatedDatabasesQueryOptions(projectId),
            )
          : Promise.resolve(),
        // Unified All Databases list (console.listDatabases on cloud,
        // TablesDB list on self-hosted) - includes type filters
        queryClient.ensureQueryData(
          consoleDatabasesQueryOptions(
            projectId,
            page - 1,
            limit,
            search ?? undefined,
            filterQueries,
          ),
        ),
      ])
    },
    component: DatabasesIndexPage,
  },
)

function DatabasesIndexPage() {
  return <View />
}
