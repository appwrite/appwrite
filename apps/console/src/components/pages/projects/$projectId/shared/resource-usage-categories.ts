export type ResourceUsageCategory = 'compute' | 'requests' | 'bandwidth'

/** Usage categories of a resource, its main one first: compute for a function, requests for a site. */
export function resourceUsageCategories(
  resourceType: 'function' | 'site',
): ResourceUsageCategory[] {
  return resourceType === 'function'
    ? ['compute', 'requests', 'bandwidth']
    : ['requests', 'bandwidth', 'compute']
}
