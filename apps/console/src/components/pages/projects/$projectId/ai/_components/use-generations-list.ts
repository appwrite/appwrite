/**
 * The state of the generations list, kept in the URL: filters, sort, page and
 * page size. The page on screen stays until the one that was asked for has
 * loaded, so changing page or filters never flashes a loading state.
 */

import { useCallback, useEffect, useMemo, useState } from 'react'
import { useLocation, useNavigate, useSearch } from '@tanstack/react-router'
import {
  AI_GENERATIONS_DEFAULT_SORT_BY,
  AI_GENERATIONS_DEFAULT_SORT_ORDER,
  useAIGenerations,
} from '@/lib/react-query/hooks'
import { AI_GENERATIONS_DEFAULT_PAGE_SIZE } from '@/lib/react-query/hooks/constants'
import {
  buildListSearchParams,
  encodeSort,
  getLimit,
  getPage,
  getQueryParam,
  getSort,
  mapToQueryParam,
  parseSort,
  queryParamToMap,
  urlFromRouterLocation,
} from '@/lib/table-filters'
import type { CompactFilterKey } from '@/lib/table-filters'

type GenerationsListSearch = {
  query?: string
  page?: number
  limit?: number
  sort?: string
}

const isDefaultSort = (sortBy: string, sortOrder: 'asc' | 'desc') =>
  sortBy === AI_GENERATIONS_DEFAULT_SORT_BY &&
  sortOrder === AI_GENERATIONS_DEFAULT_SORT_ORDER

export const AI_GENERATIONS_DEFAULT_SORT_PARAM = encodeSort(
  AI_GENERATIONS_DEFAULT_SORT_BY,
  AI_GENERATIONS_DEFAULT_SORT_ORDER,
)

/** Pass `null` as `listProjectId` to ask the API for nothing. */
export function useGenerationsList(
  projectId: string,
  listProjectId: string | null,
) {
  const navigate = useNavigate()
  const location = useLocation()
  const search = useSearch({ strict: false }) as Record<string, unknown>

  const listParams = useMemo(() => {
    const url = urlFromRouterLocation(location, window.location.origin)
    const parsed = parseSort(search.sort as string | undefined) ??
      getSort(url) ?? {
        sortBy: AI_GENERATIONS_DEFAULT_SORT_BY,
        sortOrder: AI_GENERATIONS_DEFAULT_SORT_ORDER,
      }
    const pageFromSearch = search.page != null ? Number(search.page) : undefined
    const limitFromSearch =
      search.limit != null ? Number(search.limit) : undefined
    return {
      page:
        Number.isInteger(pageFromSearch) && (pageFromSearch ?? 0) >= 1
          ? pageFromSearch!
          : getPage(url, 1),
      limit:
        Number.isInteger(limitFromSearch) && (limitFromSearch ?? 0) >= 1
          ? limitFromSearch!
          : getLimit(url, AI_GENERATIONS_DEFAULT_PAGE_SIZE),
      filterMap: queryParamToMap(
        getQueryParam(url) ?? (search.query as string | undefined) ?? null,
      ),
      sortBy: parsed.sortBy,
      sortOrder: parsed.sortOrder,
    }
  }, [search, location])

  const urlPage = listParams.page
  const urlLimit = listParams.limit
  const urlSortBy = listParams.sortBy
  const urlSortOrder = listParams.sortOrder
  const filterMap = listParams.filterMap
  const filterQueries =
    filterMap.size > 0 ? Array.from(filterMap.values()) : undefined
  const filterQueryString = filterMap.size > 0 ? mapToQueryParam(filterMap) : ''
  const encodedSort = isDefaultSort(urlSortBy, urlSortOrder)
    ? undefined
    : encodeSort(urlSortBy, urlSortOrder)

  const [requestedPage, setRequestedPage] = useState(urlPage)
  const [displayed, setDisplayed] = useState(() => ({
    page: urlPage,
    sortBy: urlSortBy,
    sortOrder: urlSortOrder,
    filterQueryString,
  }))

  useEffect(() => {
    setRequestedPage(urlPage)
  }, [urlPage])

  const displayedFilterQueries = useMemo(() => {
    const map = queryParamToMap(displayed.filterQueryString || null)
    return map.size > 0 ? Array.from(map.values()) : undefined
  }, [displayed.filterQueryString])

  const navigateToList = useCallback(
    (params: GenerationsListSearch) => {
      navigate({
        to: '/projects/$projectId/ai/generations',
        params: { projectId },
        search: (prev: Record<string, unknown>) => {
          const built = buildListSearchParams({
            query:
              'query' in params ? params.query : filterQueryString || undefined,
            page: params.page ?? 1,
            limit: params.limit ?? urlLimit,
            sort: 'sort' in params ? params.sort : encodedSort,
          })
          const next = { ...prev, ...built }
          if ((params.page ?? 1) === 1) delete next.page
          if ('query' in params && params.query === undefined) delete next.query
          if ('sort' in params && params.sort === undefined) delete next.sort
          return next
        },
        replace: true,
      })
    },
    [navigate, projectId, filterQueryString, urlLimit, encodedSort],
  )

  // Requested page: drives the fetch for what the user asked for.
  const requested = useAIGenerations(
    listProjectId,
    requestedPage - 1,
    urlLimit,
    filterQueries,
    urlSortBy,
    urlSortOrder,
  )
  // Displayed page: stays on screen until the requested page has loaded.
  const shown = useAIGenerations(
    listProjectId,
    displayed.page - 1,
    urlLimit,
    displayedFilterQueries,
    displayed.sortBy,
    displayed.sortOrder,
  )

  useEffect(() => {
    if (requested.isFetching || requested.isLoading || !requested.isFetched)
      return
    if (
      displayed.page === urlPage &&
      displayed.sortBy === urlSortBy &&
      displayed.sortOrder === urlSortOrder &&
      displayed.filterQueryString === filterQueryString
    ) {
      return
    }
    setDisplayed({
      page: urlPage,
      sortBy: urlSortBy,
      sortOrder: urlSortOrder,
      filterQueryString,
    })
  }, [
    requested.isFetching,
    requested.isLoading,
    requested.isFetched,
    urlPage,
    urlSortBy,
    urlSortOrder,
    filterQueryString,
    displayed,
  ])

  const generations = shown.generations
  const total = shown.total

  // Deleting the last generations of a later page empties it: step back to
  // the last page that has rows.
  useEffect(() => {
    if (
      shown.isFetching ||
      generations.length > 0 ||
      total === 0 ||
      displayed.page <= 1 ||
      requestedPage !== displayed.page
    ) {
      return
    }
    const lastPage = Math.max(1, Math.ceil(total / urlLimit))
    if (lastPage === displayed.page) return
    setRequestedPage(lastPage)
    navigateToList({ page: lastPage })
  }, [
    shown.isFetching,
    generations.length,
    total,
    displayed.page,
    requestedPage,
    urlLimit,
    navigateToList,
  ])

  const applyFilter = (
    compactKey: CompactFilterKey,
    queryStr: string,
    replaceKey?: CompactFilterKey,
  ) => {
    const next = new Map(filterMap)
    if (replaceKey) next.delete(replaceKey)
    next.set(compactKey, queryStr)
    navigateToList({ query: mapToQueryParam(next) || undefined, page: 1 })
  }

  const removeFilter = (compactKey: CompactFilterKey) => {
    const next = new Map(filterMap)
    next.delete(compactKey)
    navigateToList({
      query: next.size > 0 ? mapToQueryParam(next) : undefined,
      page: 1,
    })
  }

  const hasFilters = filterMap.size > 0

  return {
    generations,
    total,
    /** The page on screen, which trails the URL while the next one loads. */
    page: displayed.page,
    pageSize: urlLimit,
    sortBy: urlSortBy,
    sortOrder: urlSortOrder,
    filterMap,
    hasFilters,
    /** Whether the list on screen is the one the filters in the URL ask for. */
    filtersMatch: displayed.filterQueryString === filterQueryString,
    isLoading: shown.isLoading,
    error: shown.error,
    refetch: shown.refetch,
    goToPage: (page: number) => {
      setRequestedPage(page)
      navigateToList({ page })
    },
    changePageSize: (size: number) => {
      setRequestedPage(1)
      navigateToList({ page: 1, limit: size })
    },
    applyFilter,
    removeFilter,
    clearFilters: () => navigateToList({ query: undefined, page: 1 }),
    /** Applies a saved filter: its query and, when it has one, its sort. */
    applyQuery: (queryParam: string | undefined, sortParam?: string) =>
      navigateToList({
        query: queryParam ?? undefined,
        page: 1,
        sort: sortParam ?? undefined,
      }),
    changeSort: (sortBy: string, sortOrder: 'asc' | 'desc') =>
      navigateToList({
        page: 1,
        sort: isDefaultSort(sortBy, sortOrder)
          ? undefined
          : encodeSort(sortBy, sortOrder),
      }),
    /** Back to the first page with no filters and the default sort. */
    reset: () =>
      navigate({
        to: '/projects/$projectId/ai/generations',
        params: { projectId },
        search: { page: 1, limit: urlLimit },
        replace: true,
      }),
  }
}
