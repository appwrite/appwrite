# Development Guidelines

**Stack**: TanStack Start, Tailwind CSS, ShadCN UI. Prefer existing stack over new libraries.

---

## Core Principles

### 1. SDK Usage

- **Client-side only**: Use `src/lib/appwrite/sdk.ts` for all Appwrite operations
- **Console SDK**: `sdk.forConsole.*` for projects, account, organizations
- **Project SDK**: `sdk.forProject(projectId).*` for databases, functions, storage, etc.
- **Always use Models types**: Import `Models.*` from `@appwrite.io/console` - never guess response structure
- **Service references**: Check `node_modules/@appwrite.io/console/src/services/*.ts` for method signatures

**Quick Reference:**

```typescript
import { sdk } from '@/lib/appwrite/sdk'
import type { Models } from '@appwrite.io/console'

// Console operations
const projects = await sdk.forConsole.projects.list()

// Project operations
const projectSdk = sdk.forProject(projectId)
const databases = await projectSdk.tablesDB.list() // Returns Models.DatabaseList
```

**Unreleased API changes**: `@appwrite.io/console` is generated from the Cloud spec, so an endpoint added or changed in this repository is missing until Cloud releases the next Console SDK. Build the Console against it in the same PR:

1. `bun run sdk:preview` lays this branch's console spec over the pinned SDK's `spec.json`, builds the SDK and installs it into `node_modules` (runs the Appwrite CLI in the `appwrite` Compose service's image, since Appwrite boots only with the utopia extension: run `docker compose build appwrite` at the repository root first; no service needs to be running). `bun install --force` restores the pinned SDK.
2. Push. On a PR that changes both `apps/console` and the API, the SDK Preview workflow publishes the same build to pkg.pr.new and comments its URL.
3. Pin `@appwrite.io/console` to the build for your commit, `https://pkg.pr.new/appwrite/appwrite/@appwrite.io/console@<sha>`, so the Console build in CI uses it. The `@<pr>` URL in the comment follows the latest push, so it does not stay matched to the lockfile. Once a Console SDK release carries the change, pin that version instead.

### 2. File Organization

- **Route-aligned structure**: Components match route paths
- **Global components**: `components/global/` (layout, auth, shared, providers)
- **Page components**: `components/pages/` organized by route
- **Naming** (see below for full page naming conventions):
  - **List and detail pages**: Always `View.tsx`; export the page component as `View`. Detail pages live in `$resourceId/View.tsx` (e.g. `storage/$bucketId/View.tsx`), not in separate `*Detail.tsx` files.
  - **Dialogs**: `CreateResource.tsx` or `UploadResource.tsx` (no "Dialog" suffix); export the component with the same name as the file (e.g. `CreateBucket`, `UploadFile`).
  - **Settings/tabs**: `Settings.tsx`, `Security.tsx`, or `ResourceSettings.tsx` (e.g. `BucketSettings.tsx`, `TopicSettings.tsx`); export as `View` or a descriptive name.
- **No namespace repetition**: Never repeat a namespace in the name itself for paths, variable names, or any names. For example, use `/sites/create` not `/sites/create-site`, since we're already in the `sites` namespace.

**Import patterns:**

```typescript
// Global
import { DateTooltip } from '@/components/global/shared/DateTooltip'

// Page components (View.tsx always exports View)
import { View } from '@/components/pages/projects/$projectId/storage/View'

// Sibling components (same feature)
import { BucketSettings } from '../BucketSettings'
```

### 3. React Query Patterns

- **Extract query functions**: Export async functions from hooks for reuse in route loaders
- **Prefetch at route level**: All crucial data must be prefetched to prevent layout shifts
- **Query keys**: Consistent structure `['resource', 'scope', id, ...params]`

**Pattern:**

```typescript
// Extract function
export async function fetchProjectUsers(
  projectId: string,
  page: number,
  limit: number,
) {
  const projectSdk = sdk.forProject(projectId)
  const response = await projectSdk.users.list([
    Query.orderDesc('$createdAt'),
    Query.limit(limit),
    Query.offset(page * limit),
  ])
  return { users: response.users || [], total: response.total || 0 }
}

// Hook uses function
export function useProjectUsers(
  projectId: string,
  page: number,
  limit: number,
) {
  return useQuery({
    queryKey: ['users', 'project', projectId, page, limit],
    queryFn: () => fetchProjectUsers(projectId, page, limit),
    enabled: !!projectId,
  })
}

// Route loader uses same function
loader: async ({ params, context }) => {
  await queryClient.prefetchQuery({
    queryKey: ['users', 'project', projectId, 0, 25],
    queryFn: () => fetchProjectUsers(projectId, 0, 25),
  })
}
```

**Delete mutations and list updates:**

List queries use `refetchOnMount: false` (for prefetch). After a delete, **use `refetchQueries`** (not just `invalidateQueries`) so the list cache is updated and the UI reflects the change without a full reload.

- **After delete**: Call `await queryClient.refetchQueries({ queryKey: [...] })` in the mutation's `onSuccess`.
- **When navigating after delete**: Await refetch before navigating so the list view has fresh data when it mounts.
- **Bulk delete**: Same pattern - refetch the list query so the current view or the next view shows the updated list.

```typescript
// Delete mutation (single or bulk)
const deleteMutation = useMutation({
  mutationFn: (id: string) => projectSdk.resource.delete({ id }),
  onSuccess: async () => {
    await queryClient.refetchQueries({
      queryKey: ['resources', 'project', projectId],
    })
    toast.success('Deleted')
    navigate({ to: '/projects/$projectId/resources', params: { projectId } })
  },
})
```

### 4. Authentication

Use `RequireAuth` component wrapper:

```typescript
import { RequireAuth } from '@/components/global/auth/RequireAuth'

// Simple wrapper
<RequireAuth><MyContent /></RequireAuth>

// With auth data
<RequireAuth>
  {({ account }) => <div>Welcome {account.name}</div>}
</RequireAuth>

// Hook
const { account, isAuthenticated } = useAuth()
```

---

## UI Patterns

### Modal/Dialog Structure

```tsx
<DialogContent className="sm:max-w-md p-0">
  <DialogHeader className="px-6 pt-6 pb-4 text-left">
    <DialogTitle>Title in sentence case</DialogTitle>
    <DialogDescription className="text-[13px] mt-2">
      Description above separator
    </DialogDescription>
  </DialogHeader>
  <div className="border-t border-border" />
  <div className="px-6 pb-4 pt-0">{/* Content */}</div>
  <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
    <Button variant="outline">Cancel</Button>
    <Button>Confirm</Button>
  </div>
</DialogContent>
```

**No-content modals** (confirmations, presets with description-only copy): skip the standalone header separator and the content section. Go from header straight to the footer; the footer’s top border is the only separator.

```tsx
<DialogHeader className="px-6 pt-6 pb-4 text-left">...</DialogHeader>
<div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
  ...
</div>
```

**Rules**:

- **Title**: Use sentence case (only first letter capitalized)
- **Header spacing**: Include `pb-4` for proper spacing before separator
- **CTA buttons**: No icons in primary action buttons
- **No orphan separator**: Never render `<div className="border-t border-border" />` after the header unless a content section follows before the footer. A separator with empty space above the footer is not allowed.
- **No-content modals**: Use the no-content pattern above (see `ConfirmActionDialog`).

### Settings Card Structure

```tsx
<div className="rounded-xl border border-border bg-card/50 overflow-hidden">
  <div className="px-6 py-4">
    <h3 className="text-[15px] font-semibold text-foreground">Section Title</h3>
    <p className="text-[13px] text-muted-foreground mt-2">
      Optional description
    </p>
  </div>
  <div className="border-t border-border" />
  <div className="px-6 py-4">{/* Form fields, switches, etc. */}</div>
  {/* Footer only if has update button */}
  <div className="px-6 py-4 border-t border-border bg-muted/30">
    <Button size="sm" className="h-9 text-[13px]">
      Update
    </Button>
  </div>
</div>
```

**Rules**: Never use Card/CardHeader/CardContent components. Always include separators. Footer only for update buttons.

### Table Structure

All tables must use consistent styling matching the users table pattern for visual consistency across the application.

**Header Row Styling:**

```tsx
<TableHeader>
  <TableRow className="hover:bg-transparent border-b border-border">
    <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
      Column Name
    </TableHead>
    <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
      Another Column
    </TableHead>
    <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-right w-[100px]" />
  </TableRow>
</TableHeader>
```

**Body Row Styling:**

```tsx
<TableBody>
  {items.map((item) => (
    <TableRow key={item.$id}>
      <TableCell className="px-4 py-3">{/* Content */}</TableCell>
      <TableCell className="px-4 py-3">{/* Content */}</TableCell>
      <TableCell className="px-4 py-3 text-right">{/* Actions */}</TableCell>
    </TableRow>
  ))}
</TableBody>
```

**Rules:**

- **Header Row**: Always use `hover:bg-transparent border-b border-border` on `TableRow` in `TableHeader`
- **TableHead**: Always include `px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider`
- **Column Names**: Use uppercase/capitalized text (e.g., "User ID", "Created At"). Never use "Actions" as a column title - leave the actions column header empty.
- **TableCell**: Always use `px-4 py-3` for consistent padding
- **Actions column**: Never title it "Actions" - use an empty `TableHead` (e.g. `<TableHead className="... text-right w-[100px]" />`).
- **Special Cases**:
  - First column with checkbox: Keep `w-[40px] px-4` on `TableHead`, add `py-3` to `TableCell`
  - Columns with `pl-6 sm:pl-8`: Add `py-3` to maintain vertical consistency
  - Right-aligned columns: Add `text-right` to both `TableHead` and `TableCell` if needed
  - Width constraints: Preserve `w-[...]`, `min-w-[...]`, `max-w-[...]` classes on `TableHead`

**Complete Example:**

```tsx
<Table>
  <TableHeader>
    <TableRow className="hover:bg-transparent border-b border-border">
      <TableHead className="w-[40px] px-4">
        <Checkbox checked={allSelected} onCheckedChange={toggleAll} />
      </TableHead>
      <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
        Name
      </TableHead>
      <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider">
        Status
      </TableHead>
      <TableHead className="px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider text-right">
        Created
      </TableHead>
    </TableRow>
  </TableHeader>
  <TableBody>
    {items.map((item) => (
      <TableRow key={item.$id}>
        <TableCell className="px-4 py-3">
          <Checkbox
            checked={selectedItems.has(item.$id)}
            onCheckedChange={() => toggleItem(item.$id)}
          />
        </TableCell>
        <TableCell className="px-4 py-3">
          <span className="text-[13px] font-medium">{item.name}</span>
        </TableCell>
        <TableCell className="px-4 py-3">
          <Badge variant="success">{item.status}</Badge>
        </TableCell>
        <TableCell className="px-4 py-3 text-right">
          <DateTooltip date={item.$createdAt} />
        </TableCell>
      </TableRow>
    ))}
  </TableBody>
</Table>
```

**Reference Implementation:**

See `src/components/pages/projects/$projectId/auth/View.tsx` for the canonical users table implementation.

### Context menu and row actions menus

Context menus (right-click) and list row actions menus (⋯ `RowActionsMenuTrigger` + `DropdownMenu`) share the same action set, ordering, icons, and destructive styling rules.

**Standard ordering (top to bottom):**

- **Tabs** (list the resource tabs: `Overview`, `Deployments`, `Settings`, `Security`, etc.). No verbs here.
  Tabs must be first-level context-menu items (no nested "Tabs" submenu), followed by a separator.
- **Copy** (submenu with `Copy ID`, `Copy value` (only for row columns), `Copy link`, `Copy as JSON`). Include `Duplicate` here only where it makes sense (single resources; never for container resources like tables, buckets, databases, etc).
- **Links** (`Open in new tab`, `Open in new window`) for all context menus.
- **Delete** last. No special styling in the menu itself (see destructive styling below).

**Copy submenu must include (when applicable):**

- `Copy ID`
- `Copy name` (if resource has a name)
- `Copy link` (console route URL)
- `Copy as JSON` (full resource JSON from the API via `copyResourceAsJson`; fetch when a get endpoint exists)

**Menu item icons (required on all menus):**

Every menu item must have a leading Lucide icon with consistent spacing. Use the shared helpers from `@/components/global/shared/ContextMenuIcon`:

- **Context menus**: `<ContextMenuIcon icon={Pencil} />` before the label (or inline in the item).
- **Row actions dropdowns**: wrap the label in `<MenuItemContent icon={Pencil}>Update</MenuItemContent>`.
- **Submenu triggers**: `<MenuItemIcon icon={Copy} />` before the label (context menu or dropdown).

When a resource has both a context menu and a row ⋯ menu, **use the same icons** in both (e.g. `ApiKeyContextMenu` and `ApiKeysList`, `ProxyRuleContextMenu` and domain list dropdowns, `DeploymentListRowContextMenu` and deployment list dropdowns).

Common icon mapping:

| Action                 | Icon                       |
| ---------------------- | -------------------------- |
| Update                 | `Pencil`                   |
| Delete / Remove        | `Trash2`                   |
| Copy (submenu or item) | `Copy`                     |
| Copy link              | `Link2`                    |
| Copy as JSON           | `FileJson`                 |
| Open in new tab        | `ExternalLink`             |
| Open in new window     | `Square`                   |
| Settings               | `Settings`                 |
| Logs                   | `FileText` or `ScrollText` |
| Retry / Redeploy       | `RefreshCw`                |
| DNS Records            | `Globe`                    |
| Activate               | `Play`                     |
| Cancel build           | `XCircle`                  |
| Secret                 | `Lock`                     |
| Unmark secret          | `Eye`                      |

**Destructive action styling:**

Delete and remove actions must **not** use red text in menus, inline links, or icon buttons. Never use `variant="destructive"`, `className="text-destructive"`, `hover:text-destructive`, or `text-red-*` on menu items or row-level delete/remove controls.

Red delete styling is allowed **only** in these three places:

1. **Dedicated delete cards** (danger zone sections: `bg-destructive/5`, `border-destructive/20`, or equivalent delete-card chrome). The trigger button inside the card may use `variant="destructive"`.
2. **Dialog confirm buttons** (`Button variant="destructive"` in the dialog footer after the user chose Delete from a menu).
3. **Bulk delete action bars** (fixed bottom bar with selection count and a red `Delete` button).

Do not put a red destructive button on a form footer or list row outside those contexts (e.g. use a default/outline button that opens a confirm dialog instead).

Icon-only remove controls (dismiss preset, remove tag, remove role chip, etc.) use neutral styling (`text-muted-foreground`, `hover:text-foreground`), not red hover.

**Other rules:**

- Use `Update` label (not `Update user`, `Update team`, etc.)
- Keep action sets aligned to actual capabilities (no “View activity” if the tab doesn’t exist)
- Include a confirm dialog for destructive actions

**Reference implementations:**

- Context menu: `src/components/pages/projects/$projectId/api-keys/_components/ApiKeyContextMenu.tsx`
- Row ⋯ menu with icons: `src/components/pages/projects/$projectId/settings/Webhooks.tsx`, `src/components/global/shared/VariablesSettingsCard.tsx`
- Delete card + dialog confirm: `src/components/pages/projects/$projectId/sites/settings/DangerZoneCard.tsx`
- Bulk delete bar: `src/components/pages/organizations/$orgId/domains/View.tsx`

### Long-running task progress

Use one unified progress panel per scope (e.g. on project routes: file uploads, CSV export, CSV import together). All task types share the same card style; there is no wrapper or group header around a type.

**Structure:**

- **Single panel**: One fixed area (e.g. bottom-right) that contains all progress items. On project routes use a single panel with `GlobalUploadProgress embedded`, `CsvImportBox`, and `CsvExportBox` (or equivalent) stacked with `gap-2`. Outside that scope (e.g. root), show only the relevant progress (e.g. uploads) without the project-specific items.
- **Flat list of cards**: Do not wrap one task type in its own box (no “CSV export” / “CSV import” header, no collapse, no group dismiss). Each task is one card in a flat list. Use `w-full max-w-sm space-y-2` for the list container; each item is a standalone card.
- **Card style** (same for uploads, CSV export, CSV import): `rounded-lg border border-border bg-background p-3`. Inside: icon (status-based) + label row, then `ProgressBarRow` from `@/components/global/shared/ProgressBarRow`, then optional action (e.g. Download, View details). Provide a per-card dismiss (X button) so users can remove individual items; no “dismiss all” in a group header.
- **Icons**: `Loader2` with `animate-spin` for in-progress, `CheckCircle2` (e.g. `text-green-600`) for completed, `AlertCircle` with `text-destructive` for failed.
- **Auto-actions on completion**: When a task completes (e.g. export ready to download), trigger the action (e.g. open download URL) only when the status **transitions** to completed (track previous status in a ref). Do not run the action when the task is already completed on initial load (avoids re-downloads on reload).

**Reference:** `UploadProgress`, `CsvExportBox`, `CsvImportBox` in `components/global/`; project layout panel in `src/routes/_public/projects.$projectId.tsx`.

### Service View Pattern

Standard structure for service pages (Storage, Functions, Databases, etc.):

**Structure:**

```tsx
<div className="flex h-full flex-col">
  <ServiceHeader
    title="Service Name"
    tabs={tabs}
    activeTab={activeTab}
    searchPlaceholder="Search..."
    searchValue={searchValue}
    onSearchChange={handleSearchChange}
    createLabel="Create resource"
    onCreate={handleCreate}
    fullWidthBorder
    rightContent={<ViewToggle />}
  />
  <div className="mx-auto w-full max-w-7xl flex-1 overflow-y-auto px-4 pb-4 sm:px-6 sm:pb-6">
    {/* List/Grid view with pagination */}
  </div>
  <CreateDialog open={createDialogOpen} onOpenChange={setCreateDialogOpen} />
</div>
```

**Required features**: Route-based tabs, search, pagination (1-indexed UI, 0-indexed API), list/grid toggle, bulk selection/delete, plan limit warnings, empty states, loading states.

**State management pattern:**

```typescript
const [searchValue, setSearchValue] = useState('')
const [pageSize, setPageSize] = useState(25)
const [viewMode, setViewMode] = useState<'list' | 'grid'>('grid')
const [selectedItems, setSelectedItems] = useState<Set<string>>(new Set())

// Pagination: requested page (user intent) vs displayed page (what we show)
const [requestedPage, setRequestedPage] = useState(1) // 1-indexed for UI
const [displayedPage, setDisplayedPage] = useState(1)
```

**Pagination (no-flash):** Keep the current page visible until the next page's data has loaded. Use two page values and two queries:

- **requestedPage** – Page the user asked for (e.g. clicked "Next"); drives the fetch for the new page.
- **displayedPage** – Page whose data is actually shown; only update when that page's fetch has finished (`!isFetching && requestedPage !== displayedPage`).

Fetch the **requested** page (to get `isFetching` and trigger load) and the **displayed** page (to get the list and total to render). Use the **displayed** query's data and total for the list and for `<Pagination>` (e.g. `currentPage={displayedPage}`, `totalItems={displayedTotal ?? total}`). Only show full loading when there is no data to show (`displayedLoading && items.length === 0`). On page change, update only `requestedPage`; on search or page-size change, set both to 1.

Reference: `src/components/pages/projects/$projectId/storage/View.tsx`, `SiteLogs.tsx`, `Deployments.tsx`.

**Filters (table/list):** Use the global filters component (`FiltersPopover`) with URL-backed state (`query` search param). Do **not** show a loading state when filters (or page) change - keep showing the previous list until the new data is ready. Use `placeholderData: keepPreviousData` on the list query so React Query keeps the previous result while the new request is in flight. Use different empty-state copy when there are no items at all vs when filters return no results.

**How to add filters to a list:**

1. **Filter config** – In `src/lib/table-filters/filter-configs/` add a column config (e.g. `dns-records.ts`) and export from `@/lib/table-filters`. For enum columns set `optional: false` when the attribute is always set (so "is null" / "is not null" are hidden).
2. **URL state** – Parse `query` from the route search (e.g. `getQueryParam`, `queryParamToMap`). Derive `filterQueries = filterMap.size > 0 ? Array.from(filterMap.values()) : undefined` and pass to the list fetch/hook.
3. **Query options** – Add `placeholderData: keepPreviousData` to the list `queryOptions` so the UI keeps showing the previous list until the filtered (or paginated) request completes. Do **not** show a loading spinner or empty table when the query key changes (e.g. after applying a filter).
4. **Loader** – When the route has a `query` param (filters), skip prefetching the unfiltered list so only one request runs (the filtered one). Prefetch unfiltered first page only when there is no `query` param.
5. **View** – Render `<FiltersPopover>` with `columns`, `filterMap`, `onRemoveFilter`, `onClearAll`, `onApplyFilter`. On apply/remove/clear, navigate with updated `search.query` (and reset page to 1). Never use loader `initialData` for the list when filters are active (so the table never shows unfiltered data).
6. **Empty state** – When the list is empty: if filters are active show e.g. "No records match your filters" / "Try adjusting or clearing filters"; if no filters show e.g. "No DNS records" / "Add your first DNS record to get started".

Example (DNS records on domain detail): `src/lib/table-filters/filter-configs/dns-records.ts`, `src/components/pages/organizations/$orgId/domains/$domainId/View.tsx`, `src/routes/_public/organizations.$orgId.domains.$domainId.index.tsx`, and `domainRecordsQueryOptions` in `src/lib/react-query/hooks/domains.ts`.

---

## UX Guidelines

### Button Behavior

- **Never change button text during actions** - Keep text consistent, use `disabled` state
- **Use "Update" not "Edit"** - Align with API terminology
- **Disable with tooltip, don't hide** - Always prefer disabling buttons with a tooltip explaining why they are disabled over hiding them completely. This helps users understand what actions exist and why they can't perform them (e.g., "Upgrade your plan to access this feature", "Complete the form to continue"). Only hide buttons if explicitly requested.
- **No tooltip on text buttons** - Buttons that already have a text label (not just an icon) don't need a tooltip in addition to the label.

### Loading & Navigation

- **No individual loaders** - Rely on fullscreen loader for initial load
- **Stay on current page** - Until next page is ready to prevent layout shifts
- **Prefetch crucial data** - All critical API calls at route level
- **List pages: same default limit in loader and View** - Route and View must use the same default limit (same constant) so prefetched query key matches and no loading flash occurs. See "Route Prefetching" → "List pages: loader and View must use the same default limit".
- **Never define `pendingComponent` on list / tab / detail routes that prefetch data** - TanStack Router shows the pending UI as soon as navigation starts, replacing the previous page with "Loading…" even when the loader is fast or the cache is warm. This breaks the "stay on current page" rule and creates a flash of loading state. Omit `pendingComponent` so the **previous page stays visible** until the loader resolves, then the new page mounts with data already in the React Query cache. Only use `pendingComponent` for **standalone wizards** (e.g. `sites/create`, `functions/create`) where there is no previous page to keep visible.

#### Why "Loading rows…" (or any loader flash) appears on a tab/list route

Symptoms: clicking into a row/document/tab shows a "Loading rows…" / "Loading…" message instead of staying on the current page until data is ready.

Checklist (in this order):

1. **`pendingComponent` is defined on the route.** Remove it. The route should rely on the loader + cached data for the next view's first paint. (See rule above.)
2. **Loader and View use different default page sizes.** The loader prefetches `tableRowsQueryOptions(..., page-1, LIMIT_A, ...)` but the View calls `useProjectTableRows(..., page-1, LIMIT_B, ...)` with a different default. Different limits → different query keys → cache miss → loading spinner. **Fix:** import the **same shared constant** from `@/lib/react-query/hooks/constants` (e.g. `ROWS_DEFAULT_PAGE_SIZE`, `DEFAULT_PAGE_SIZE`) in both the route file and the View - never re-declare a local `const ROWS_PER_PAGE = 25` in the route; that's how route and View silently drift out of sync.
3. **Loader and View pass different sort/filter/search defaults.** The query key includes `search`, `order`, `sortBy`, and `filterQueries`. If the loader passes `'desc' / '$createdAt' / undefined` but the View first reads URL state and passes something else (or `null` vs `undefined`, or an empty array vs `undefined`), the keys won't match. **Fix:** normalize on both sides (e.g. `search?.trim() || undefined`, `filterMap.size > 0 ? Array.from(filterMap.values()) : undefined`) and use the **same default sort constants** in both the route and the View.
4. **Loader uses `fetchQuery` instead of `ensureQueryData`.** `fetchQuery` always re-fetches and ignores the cache, which can race with the View's hook. Use `ensureQueryData` (or `prefetchQuery`) so warm cache hits return instantly.
5. **Confirm with React Query devtools** that the query key the **View** subscribes to is **byte-identical** to the key the loader prefetched. If they differ, fix whichever side is wrong.

### Form Behavior

- **Reset after submission** - All creation forms reset and close dialog on success
- **Row ID input** - Show `IdInput` only during creation, optional custom ID or auto-generate

### Copy

- **No em dashes** - Never use the Unicode em dash character (U+2014). For empty or N/A table cells, use a regular hyphen (`-`). In prose, prefer a period, comma, colon, or parentheses instead of dash punctuation.
- **All copy must be translatable** - Wrap every new user-facing string in `t('...')` and add a dictionary entry for each supported language. See "Internationalization (i18n)" for the full workflow, style guide, and what not to wrap.

### Visual Design

- **Service avatars**: Always neutral (`bg-muted text-muted-foreground`), never colored
- **Button icon spacing**: Use `mr-1.5` or `gap-1.5`, not `mr-2` or larger
- **Date tooltips**: Always include when showing dates for timezone clarity
- **Wizard headers are title-only**: Never pass a description, subtitle, or helper line to `WizardLayout`. The header is the title (and close/back). Put explanation in the page body, on a field, or omit it.
- **Theme colors in code**: Tokens such as `--border` and `--muted` are complete oklch colors. Use `var(--border)` in SVG props and inline styles, and `color-mix(in oklab, var(--muted) 30%, transparent)` for transparency (`color-mix(in_oklab,var(--primary)_35%,transparent)` inside Tailwind arbitrary values). Never wrap a token in `hsl()`: `hsl(var(--border))` computes to no color, so the grid line, border or fill disappears.
- **Chart grids**: Every chart in a card or panel draws `<CartesianGrid strokeDasharray="3 3" stroke="var(--border)" vertical={false} />`, so all charts read the same. Only sparklines (stat tiles, resource cards, list rows) skip it.

### Date and time (Appwrite datetimes)

- **`DateTimePicker timeZoneMode="preferred"`**: Appwrite datetime fields only. Postgres/MySQL columns (any datetime type), `FiltersPopoverContent` and role drawers keep the default browser mode.
- **Display zone**: Per device in localStorage `console.datetime.timeZone`, read with `useDisplayTimeZone()` from `@/lib/timezones`. No stored value means the browser zone.
- **Grid cells**: Format Appwrite datetime cells with `createInstantCellFormatter(timeZone)` from `@/lib/spreadsheet-cell-formatting` and put `<DisplayTimeZoneBadge />` in their headers; copy paths keep reading raw values.

### Viewport units (CRITICAL - fixes mobile/iPad layout bugs)

**Never use `vh`** (or `h-screen`, `min-h-screen`, `max-h-screen`). On iOS Safari, iPadOS, Chrome on Android, and any browser with a dynamic toolbar, `100vh` refers to the _layout viewport_, which is taller than the actually visible viewport when browser chrome (URL bar, toolbar) is on screen. Anything sized via `vh` extends below the visible area, hiding sticky footers, CTAs, and dialog actions.

**Always use the dynamic viewport units instead:**

- **`dvh` / `dvw`** - dynamic viewport (resizes when chrome appears/hides). Default choice for most layouts.
- **`svh` / `svw`** - small viewport (smallest possible). Use for `min-h-svh` on full-page auth-style screens where you never want the layout to jump.
- **`lvh` / `lvw`** - large viewport (largest possible). Rarely needed.

**Tailwind tokens:**

```tsx
// Correct
<div className="h-dvh">          {/* fullscreen overlay */}
<div className="min-h-svh">      {/* full-page screen */}
<div className="h-[100dvh]">     {/* fullscreen wizard / dialog */}
<div className="max-h-[90dvh]"> {/* tall dialog content */}
<div className="max-h-[min(40dvh,300px)]"> {/* responsive cap */}

// Wrong - will be cut off on iPad/mobile
<div className="h-screen">
<div className="max-h-[90vh]">
<div style={{ height: 'calc(100vh - 4rem)' }}>
```

**Inline styles** must use the same units (`'100dvh'`, `'calc(85dvh - 52px)'`, etc.).

**Reference**: `src/components/global/shared/WizardLayout.tsx` - the fullscreen wizard container uses `h-[100dvh] max-h-[100dvh] overflow-hidden` so the inner flex layout (`shrink-0` header + `flex-1 min-h-0 overflow-y-auto` content + `shrink-0` footer) always reserves space for the sticky footer.

### Badge style

Use the status-style badge variants so all badges share the same design (tinted background, colored text, subtle border) and differ only by color. Do not mix in solid variants like `destructive` or `secondary` for status/labels when a status variant exists.

- **Same design**: Use `variant="error"` | `variant="warning"` | `variant="success"` | `variant="info"` (and other status variants in `badge.tsx`) so the visual treatment is consistent.
- **Semantics**: Use `error` for negative/expired/failed, `warning` for expiring soon/pending, `success` for positive/completed/verified, `info` for neutral/informational (e.g. scope count).
- **Inline with text**: When badges sit next to labels or in tight rows, use `className="text-[10px] shrink-0"` for consistent size.

**Reference:** `src/components/pages/projects/$projectId/shared/ApiKeysList.tsx` (Expired, Expires soon, scopes badges).

---

## SDK Service Reference

**Console SDK** (`sdk.forConsole`):

- `account` - Account, auth, sessions, MFA, billing, payments → `services/account.ts`
- `organizations` - Org management, billing, credits, invoices, plans → `services/organizations.ts`
- `projects` - Project management, API keys, platforms, webhooks → `services/projects.ts`
- `domains` - Domain management, DNS records, presets → `services/domains.ts`
- `console` - Campaigns, coupons, plans, regions, resources → `services/console.ts`
- `teams`, `vcs`, `backups`, `assistant` (legacy chat), `avatars` → See service files
- `agent` - Agent conversations, messages, MCPs, memories, models, automations → **not** from the SDK. The agent API has not merged into cloud `main`, so `sdk.forConsole.agent` is the hand-written client in `@/lib/appwrite/agent`. Keep it in step with `src/Appwrite/Cloud/Platform/Modules/Agent`, and delete it for the generated service once the API ships.

**Project SDK** (`sdk.forProject(projectId)`):

- `tablesDB` - Table-based databases → `services/tables-db.ts`
- `documentsDB` - Document-based databases → `services/documents-db.ts`
- `vectorsDB` - Vector databases → `services/vectors-db.ts`
- `postgresql`, `mysql`, `mongo` - Dedicated database engines (replaced the removed `compute` service) → `services/postgresql.ts`, `services/mysql.ts`, `services/mongo.ts`. Route calls by engine via `dedicatedEngineService()` in `@/lib/databases/dedicated-engine`.
- `functions` - Functions, deployments, executions, variables → `services/functions.ts`
- `storage` - Buckets, files, previews → `services/storage.ts`
- `users` - User management, identities, sessions, MFA → `services/users.ts`
- `messaging` - Email, push, SMS, providers, topics → `services/messaging.ts`
- `sites`, `migrations`, `proxy`, `tokens`, `graphql`, `realtime`, `health`, `locale`, `project` → See service files
- `reviews` - AI code review of GitHub pull requests: reviews with their findings, and the repositories they run for → **not** from the SDK yet. `sdk.forProject(id).reviews` is the hand-written client in `@/lib/appwrite/reviews`. Keep it in step with `src/Appwrite/Platform/Modules/Reviews`, and delete it for the generated service once a Console SDK release carries it. The Review section shows only when `features.reviews` is on and console variables report `_APP_REVIEWS_ENABLED` (`isReviewsEnabled`), because self-hosted instances run the review service only when they opt in.
- `ai` - AI generations (text, image, speech, video), model providers with the models they offer, guardrails, and the project's AI data policy → `services/ai.ts`; the data policy is `project.updateAIDataPolicy`, read with `project.getPolicy`. Read `createTextGenerationStream` through `readTextGenerationStream` (`@/lib/ai/text-stream`), which adds an `AbortSignal` to it. The AI product is Cloud only, behind `features.ai`, and needs a plan with `supportsAI` (`shared/AIPlanGate.tsx`). A guardrail checks only the API keys, functions and sites whose `guardrailIds` list it: pick them with `shared/GuardrailsPicker.tsx`.

**Usage**: Always check service files for exact method signatures. Methods support object/positional args. List methods support `queries`, `search`, `total`.

---

## Models Types

**Always use `Models.*` from `@appwrite.io/console`** - Never guess response structure.

**Common patterns:**

- List methods → `Models.*List` (e.g., `Models.DatabaseList`, `Models.UserList`)
- Get/Create/Update → Individual models (e.g., `Models.Database`, `Models.User`)

**Example:**

```typescript
import type { Models } from '@appwrite.io/console'

async function fetchDatabases(projectId: string): Promise<Models.DatabaseList> {
  const projectSdk = sdk.forProject(projectId)
  return await projectSdk.tablesDB.list() // TypeScript knows structure
}
```

**Reference**: `node_modules/@appwrite.io/console/src/models.ts`

---

## Route Prefetching

**Critical data must be prefetched** to prevent layout shifts.

### loader for Data Loading

**loader:**

- **Blocks navigation** until all awaited promises complete
- Runs for each route, ensuring data is ready before component renders
- Best for: All critical data (layout data, page-specific data)
- Use `await` on all critical data fetches to ensure proper blocking

**beforeLoad:**

- Only use for redirects or validation (not data loading)
- Runs before loader, but should not be used for data fetching

**When to use each:**

- **loader**: All critical data (project, organization plan, lists, detail views)
- **prefetchQuery**: Only for truly optional/non-critical data (doesn't block)

### React Query Methods

**fetchQuery / ensureQueryData** (use in loaders for critical data):

- **Blocks navigation** until data is ready when properly awaited
- `fetchQuery`: Always fetches (ignores cache) - **AVOID** for prefetched data
- `ensureQueryData`: Uses cache if fresh, fetches if stale/missing - **USE THIS** for prefetched data
- Use for: Critical data that must be available before rendering
- **Always await** these calls to ensure navigation blocks until data is ready

**prefetchQuery** (use for optional data):

- **Does NOT block** navigation
- Fetches in background, doesn't wait
- Use for: Optional data, supporting data, non-critical prefetching

### QueryOptions Pattern (CRITICAL - Prevents Duplicate API Calls)

**Always use `queryOptions` pattern for hooks that are prefetched in route loaders.** This ensures the route loader and component hook share the exact same query configuration, preventing duplicate API calls.

**Step 1: Create `queryOptions` function in hooks file**

```typescript
import { queryOptions } from '@tanstack/react-query'

// In hooks file (e.g., src/lib/react-query/hooks/storage.ts)

/**
 * Query options for fetching paginated buckets for a project
 *
 * This can be used in both route loaders and hooks to ensure consistent query configuration.
 */
export function bucketsQueryOptions(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
) {
  return queryOptions({
    queryKey: ['buckets', 'project', projectId, page, limit, search],
    queryFn: () => fetchProjectBuckets(projectId!, page, limit, search),
    enabled: !!projectId,
    staleTime: DEFAULT_STALE_TIME,
    retry: false, // Don't retry on error
    refetchOnMount: false, // Data is prefetched in route loader, no need to refetch on mount
    refetchOnWindowFocus: false, // Prevent refetch when switching tabs/windows
    refetchOnReconnect: false, // Prevent refetch on network reconnect
    // Don't keep disabled queries in cache
    gcTime: projectId ? 5 * 60 * 1000 : 0,
  })
}
```

**Step 2: Update hook to use `queryOptions`**

```typescript
export function useProjectBuckets(
  projectId: string | null | undefined,
  page: number = 0,
  limit: number = DEFAULT_PAGE_SIZE,
  search?: string,
) {
  const {
    data: bucketsData,
    isLoading,
    isFetching,
    error,
    refetch,
  } = useQuery(bucketsQueryOptions(projectId, page, limit, search))

  // ... rest of hook implementation
}
```

**Step 3: Use `queryOptions` in route loader**

```typescript
// Route loader (e.g., src/routes/_public/projects.$projectId.storage.index.tsx)
import {
  bucketsQueryOptions,
  fetchProject,
  fetchOrganizationPlan,
} from '@/lib/react-query/hooks'

export const Route = createFileRoute('/_public/projects/$projectId/storage/')({
  loader: async ({ params, context }) => {
    if (typeof window === 'undefined') return

    const { projectId } = params
    const { queryClient } = context

    // Critical layout data - blocks navigation until ready
    const projectData = await queryClient.ensureQueryData({
      queryKey: ['project', projectId],
      queryFn: () => fetchProject(projectId),
      staleTime: 5 * 60 * 1000,
    })

    // Organization plan - blocks navigation until ready
    if (projectData?.teamId) {
      await queryClient
        .ensureQueryData({
          queryKey: ['organization', 'plan', projectData.teamId],
          queryFn: () => fetchOrganizationPlan(projectData.teamId),
          staleTime: 5 * 60 * 1000,
        })
        .catch(() => {
          // Ignore errors for optional data
        })
    }

    // Page-specific critical data - USE queryOptions to prevent duplicate calls
    await queryClient.ensureQueryData(
      bucketsQueryOptions(projectId, 0, DEFAULT_PAGE_SIZE, ''),
    )

    // Optional data - doesn't block
    queryClient
      .prefetchQuery({
        queryKey: ['optional-data', projectId],
        queryFn: () => fetchOptional(projectId),
      })
      .catch(() => {
        // Don't block navigation on optional data errors
      })
  },
})
```

**Why This Works:**

1. **Shared Configuration**: Route loader and hook use the exact same `queryOptions`, ensuring identical query keys and settings
2. **Cache Matching**: React Query recognizes prefetched data because query keys match exactly
3. **No Duplicates**: `ensureQueryData` uses cached data if fresh, and hook reads from same cache
4. **Type Safety**: TypeScript ensures query keys and functions match between loader and hook

**List pages: loader and View must use the same default limit (CRITICAL – prevents layout shift)**

- The route loader prefetches list data using **URL-derived params** (page, limit, search, filters). The View reads the same params from the URL (or from route-passed search) and calls the same hook with the same arguments.
- **If the default limit differs** (e.g. loader uses `25`, View uses `DEFAULT_PAGE_SIZE` = `10`), the **query keys will not match**. The View will get a cache miss, show a loading state, and cause a layout shift even though the loader already fetched data.
- **Rule:** Use the **same constant** for the default limit in both the route and the View. Import from `@/lib/react-query/hooks/constants` (e.g. `DEFAULT_PAGE_SIZE`, `ROWS_DEFAULT_PAGE_SIZE`) and use it in:
  - **Route:** `getLimit(url, DEFAULT_PAGE_SIZE)` (or the chosen constant) and in `queryOptions(projectId, page - 1, limit, ...)`.
  - **View:** `getLimit(url, DEFAULT_PAGE_SIZE)` (or same constant) and `urlLimit = listParams?.limit ?? DEFAULT_PAGE_SIZE`, and pass that `urlLimit` into the hook.
- **Do not** define a local constant in the route (e.g. `const SITES_PER_PAGE = 25`) unless the View uses the exact same value for its default limit; otherwise prefer a shared constant from `constants.ts` so route and View cannot drift.
- **Required:** Do **not** define `pendingComponent` on list/tab routes. With prefetching in place, the previous page must stay visible until the loader completes; the new list then renders with data already in cache and no intermediate "Loading…" UI. `pendingComponent` defeats this and forces a loader flash on every navigation. (See "Loading & Navigation" → "Why 'Loading rows…' appears" for the full troubleshooting checklist.)

**When to Use QueryOptions:**

- ✅ **DO**: Use for all hooks that are prefetched in route loaders (buckets, functions, databases, users, providers, etc.)
- ✅ **DO**: Use for list views that are loaded on initial page load
- ❌ **DON'T**: Use for hooks that are only called conditionally or on user interaction
- ❌ **DON'T**: Use for single resource queries that aren't prefetched (unless you want to prefetch them)

**Critical data to prefetch:**

- Initial page of list data (page 0, no search)
- Total count for limit checking
- Project data (for plan limits)
- Organization plan (for limit checking)
- Detail page data

**Don't prefetch:**

- Search results (user hasn't searched)
- Filtered data (no filters applied)
- Subsequent pages (only page 1)
- Optional/conditional data

### Detail page: no loading flash (initialData pattern)

**Goal:** When navigating to a detail page (e.g. domain detail, bucket detail), the user must never see "Loading…", "Not found", or a loading placeholder. The current page stays visible until the new page is fully ready, then we transition with data already rendered.

**Why cache-only isn’t enough:** Even with `fetchQuery` in the loader (same keys as hooks), the View can mount before the cache is visible to React Query, causing a brief "Not found" or "Loading…" flash. Passing **loader data as `initialData`** into the View guarantees the first paint has data.

**Checklist for a new detail page:**

1. **Parent layouts:** No loader on the detail layout (e.g. `$domainId`, `$bucketId`). Only the **leaf** route that renders the detail page has a loader. The **list** layout must not fetch the list when navigating to a detail route (or have no loader at all so only the list index fetches the list).
2. **Detail route loader:**
   - Use `queryClient.fetchQuery({ queryKey, queryFn, staleTime })` with **exact same keys** as the hooks (so cache is populated).
   - **Return** the fetched data from the loader (e.g. `return { resource, listData }`).
3. **Route component:** Call `Route.useLoaderData()` and pass it to the View as `initialData`.
4. **View component:**
   - Accept optional `initialData?: { resource; listData? }` (or whatever the page needs).
   - Use `resource = dataFromHook ?? initialData?.resource` (and same for list data on first page) so the first paint uses loader data.
   - Show "Not found" only when `!resource && !initialData?.resource && !loading` (never while loading or when initialData is present).
   - For list/table content, use initialData for the first page when the hook hasn’t returned yet (e.g. `isFirstPage && initialData?.listData ? … : dataFromHook`), and only show "Loading…" when you truly have no data and are loading.

**Reference implementation:**

- **Route (loader returns data, component passes initialData):** `src/routes/_public/organizations.$orgId.domains.$domainId.index.tsx`
- **View (initialData prop, no flash):** `src/components/pages/organizations/$orgId/domains/$domainId/View.tsx` (see `DomainDetailInitialData`, `initialData` prop, and use of `domainFromHook ?? initialData?.domain` and first-page records from `initialData.records`).

**Route pattern (detail index):**

```typescript
// 1. Loader: fetchQuery (same keys as hooks) AND return data
loader: async ({ params, context }) => {
  if (typeof window === 'undefined') return undefined
  const { resourceId } = params
  const { queryClient } = context
  if (!resourceId) return undefined

  const [resource, listData] = await Promise.all([
    queryClient.fetchQuery({
      queryKey: ['resource', resourceId],
      queryFn: () => fetchResource(resourceId),
      staleTime: 30 * 1000,
    }),
    queryClient.fetchQuery({
      queryKey: ['list', 'resource', resourceId, 0, PAGE_SIZE],
      queryFn: () => fetchList(resourceId, 0, PAGE_SIZE),
      staleTime: 30 * 1000,
    }),
  ])
  return { resource, listData }
},
component: DetailPage,
})

function DetailPage() {
  const { resourceId } = Route.useParams()
  const loaderData = Route.useLoaderData()
  return (
    <View
      key={`resource-${resourceId}`}
      initialData={loaderData ? { resource: loaderData.resource, listData: loaderData.listData } : undefined}
    />
  )
}
```

**View pattern (optional initialData, no flash):**

```typescript
type DetailInitialData = { resource: Resource; listData?: { items: Item[]; total: number } }
type ViewProps = { initialData?: DetailInitialData }

export function View({ initialData }: ViewProps = {}) {
  const { data: resourceFromHook, isLoading: resourceLoading } = useResource(resourceId)
  const resource = resourceFromHook ?? initialData?.resource

  const { items: itemsFromHook, total: totalFromHook, isLoading: listLoading } = useList(resourceId, pageIndexed, pageSize)
  const isFirstPage = currentPage === 1
  const items = isFirstPage && initialData?.listData && !itemsFromHook?.length
    ? initialData.listData.items
    : itemsFromHook ?? []
  const total = isFirstPage && initialData?.listData ? (totalFromHook ?? initialData.listData.total) : totalFromHook ?? 0

  // Never show "Not found" while loading or when we have initialData
  if (!resource && !initialData?.resource && !resourceLoading) {
    return <NotFound />
  }

  // Only show "Loading list…" when we have no items and we're loading (not when initialData supplied first page)
  if (listLoading && items.length === 0) {
    return <LoadingList />
  }

  return ( /* full page with resource and items */ )
}
```

---

## File Structure Details

### Directory Organization

```
src/components/
├── global/              # Truly global components
│   ├── layout/         # Header, Sidebar, Footer
│   ├── auth/           # RequireAuth, LoginForm
│   ├── shared/         # DateTooltip, CopyableId, Pagination
│   └── providers/      # AIChat, DebugMode
│
├── pages/              # Page-specific, route-aligned
│   ├── projects/$projectId/
│   │   ├── storage/View.tsx
│   │   ├── storage/$bucketId/View.tsx
│   │   ├── storage/files/$fileId/View.tsx
│   │   ├── storage/_components/     # non-page UI (dialogs, cards)
│   │   │   ├── CreateBucket.tsx
│   │   │   ├── BucketSettings.tsx
│   │   │   └── ...
│   │   ├── sites/View.tsx           # list
│   │   ├── sites/usage/View.tsx      # sub-route = nested folder
│   │   ├── sites/Layout.tsx          # layout for $siteId (not a page)
│   │   ├── sites/Deployments.tsx     # tab pages (export View)
│   │   ├── sites/deployments/$deploymentId/View.tsx
│   │   └── shared/    # Project-specific shared
│   └── organizations/$orgId/
│
└── ui/                 # ShadCN (do not modify)
```

### Naming Conventions

Use these consistently so page and component names are predictable:

- **List and detail pages**: File = `View.tsx`; export the page component as `View`. Use one `View.tsx` per route segment (e.g. `storage/View.tsx` for list, `storage/$bucketId/View.tsx` for bucket detail). Do not add separate `*Detail.tsx` files for detail pages.
- **Detail routes**: Put the detail page in `$resourceId/View.tsx` (e.g. `storage/$bucketId/View.tsx`, `messaging/$messageId/View.tsx`), not in a sibling `*Detail.tsx`.
- **Dialogs**: File = `CreateResource.tsx` or `UploadResource.tsx` (no "Dialog" in the filename); export the component with the same name as the file (e.g. `CreateBucket`, `UploadFile`).
- **Settings / tabs**: File = `Settings.tsx`, `Security.tsx`, or `ResourceSettings.tsx` (e.g. `BucketSettings.tsx`, `TopicSettings.tsx`); export as `View` or a descriptive name.
- **Other shared UI**: Descriptive names (`BucketSettings.tsx`, `FileSecurity.tsx`).

### Folder-Route Alignment

- Route: `/projects/$projectId/storage` → `pages/projects/$projectId/storage/`
- Route: `/projects/$projectId/storage/$bucketId` → `pages/projects/$projectId/storage/$bucketId/`
- Route: `/projects/$projectId/storage/$bucketId/files/$fileId` → `pages/projects/$projectId/storage/files/$fileId/`

### When to nest vs keep flat

**Mirror the URL with folders.** Each **route segment** (path part) should usually get a folder, and the **page** for that segment is `View.tsx` inside it.

- **Nest** when the route has another segment:  
  `/sites/usage` → `sites/usage/View.tsx`  
  `/sites/$siteId/deployments` → `sites/$siteId/deployments/View.tsx`  
  So: list = `service/View.tsx`, sub-page = `service/segment/View.tsx`, detail = `service/$id/View.tsx` or `service/$id/segment/View.tsx`.

- **Keep flat** only when a segment has a single page and no children (e.g. one-off wizards or modals). Then one file like `CreateSiteView.tsx` or `AddDomain.tsx` in the parent folder is fine.

- **No namespace repetition:** We're already under `sites/`, so avoid repeating "Site" in file or component names. Use `Deployments.tsx` (or `deployments/View.tsx`), not `SiteDeployments.tsx`; use `usage/View.tsx`, not `SitesUsageView.tsx`.

### When to use View.tsx vs a specific name

- **Use `View.tsx`** for every **page** (a route that renders a full screen or tab content). The file is always `View.tsx`; the exported component is always `View`. So: list page = `View.tsx`, detail page = `$resourceId/View.tsx`, tab page = `segment/View.tsx` (e.g. `deployments/View.tsx`, `settings/View.tsx`).

- **Use a specific name** only for **non-page** UI: layout wrappers (`Layout.tsx`), dialogs (`CreateBucket.tsx`), cards (`BucketSettings.tsx`), wizards (e.g. `CreateSiteView.tsx` for a multi-step flow). Those are not "the page for a segment"; they're shared components or flows, so a descriptive name is correct.

**Summary:** If it's the main component for a route segment → put it in a folder that matches the segment and name the file `View.tsx` (export `View`). If it's a layout, dialog, or shared card → use a descriptive filename.

### Non-page UI: `_components/` folder

Keep **non-page UI** (dialogs, cards, drawers, editors, modals) in a dedicated subfolder so they’re easy to spot and don’t mix with route-aligned pages.

- **Folder name:** `_components/` (underscore = “internal to this feature”, not a route segment).
- **What goes in:** Dialogs (`CreateBucket.tsx`, `UploadFile.tsx`), settings/security cards (`BucketSettings.tsx`, `BucketSecurity.tsx`), drawers (`ApiKeyDrawer.tsx`), editors (`PermissionsEditor.tsx`, `CronScheduleEditor.tsx`), and any other UI that is **not** the main component for a route segment.
- **What stays at top level:** Only route-aligned pages and layout: `View.tsx`, `Layout.tsx`, segment folders (`$bucketId/`, `usage/`, `deployments/`), and segment page files (`Deployments.tsx`, `Settings.tsx` that export `View`).

**Example:**

```
storage/
├── View.tsx                    # list page
├── $bucketId/
│   └── View.tsx                # bucket detail page
├── files/$fileId/View.tsx      # file detail page
└── _components/                # non-page UI for this feature
    ├── CreateBucket.tsx
    ├── UploadFile.tsx
    ├── BucketSettings.tsx
    ├── BucketSecurity.tsx
    └── FileSecurity.tsx
```

**Import from pages:** `import { CreateBucket } from './_components/CreateBucket'` (or `from '../_components/...'` when inside a subfolder like `$bucketId/`).

---

## Service View Implementation

### Tab Navigation (Route-Based)

```typescript
const activeTab = useMemo(() => {
  const pathParts = location.pathname.split('/').filter(Boolean)
  const serviceIndex = pathParts.findIndex((part) => part === 'service-name')
  if (serviceIndex >= 0 && pathParts[serviceIndex + 1]) {
    const tab = pathParts[serviceIndex + 1]
    if (['tab1', 'tab2'].includes(tab)) return tab
  }
  return 'main-tab'
}, [location.pathname])

const tabs = [
  {
    id: 'main-tab',
    label: 'Main',
    count: total,
    to: '/projects/$projectId/service/',
    params: { projectId },
  },
  {
    id: 'other-tab',
    label: 'Other',
    to: '/projects/$projectId/service/other',
    params: { projectId },
  },
]
```

### Data Fetching

```typescript
// Main query (with search)
const { resources, total, isLoading } = useProjectResources(
  projectId,
  pageIndexed,
  pageSize,
  searchValue,
)

// Total count for limit checking (without search)
const { data: totalData } = useQuery({
  queryKey: ['resources', 'project', projectId, 'total'],
  queryFn: () => fetchProjectResources(projectId!, 0, 1, ''),
  enabled: !!projectId,
})
const totalCount = totalData?.total || 0
```

### Plan Limit Checking

```typescript
const { project } = useProject(projectId)
const { plan } = useOrganizationPlan(project?.teamId)
const limit = plan?.resources ?? 0
const isCreateDisabled = limit > 0 && totalCount >= limit
```

### List/Grid Views

- **List**: Table with checkboxes, bulk selection, pagination
- **Grid**: ResourceCard components in responsive grid
- **Empty states**: Different for empty vs. no search results
- **Loading**: Show message while fetching

### Bulk Operations

- **Selection**: Checkboxes in list view, clear on navigation/search
- **Action bar**: Fixed bottom, shows count and delete button
- **Confirmation**: Dialog with item count, destructive action

---

## Code Examples

### Complete Service View

See `src/components/pages/projects/$projectId/storage/View.tsx` for full implementation reference.

### Settings Cards

See these files for card structure examples:

- `src/components/pages/projects/$projectId/storage/BucketSettings.tsx`
- `src/components/pages/projects/$projectId/settings/Overview.tsx`
- `src/components/pages/organizations/$orgId/domains/$domainId/View.tsx`

### Modal Patterns

Follow the modal structure pattern above. For no-content modals, skip content section.

---

## Quick Reference

| Task                    | Pattern                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Fetch data              | Extract query function, use in hook + route loader                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Pagination              | requestedPage + displayedPage; use displayed data/total for list and Pagination until new page loads                                                                                                                                                                                                                                                                                                                                                                                                             |
| Filters                 | FiltersPopover + URL `query`; `placeholderData: keepPreviousData` on list query; no loading state when filters change; different empty state for "no items" vs "no results for filters" (see "Filters (table/list)")                                                                                                                                                                                                                                                                                             |
| Delete resource         | Use `refetchQueries` (not `invalidateQueries`) in onSuccess so list updates without reload                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Create resource         | Form resets and closes dialog on success                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| Update resource         | Use "Update" terminology, not "Edit"                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Button during action    | Keep text, use `disabled` state                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Unavailable action      | Disable button with tooltip, don't hide                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| Text buttons            | No tooltip when button has a text label (tooltips only for icon-only buttons)                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Em dashes               | Never use the Unicode em dash (U+2014); use `-` for empty/N/A cells, or a period, comma, colon, or parentheses in prose                                                                                                                                                                                                                                                                                                                                                                                          |
| Service avatar          | `bg-muted text-muted-foreground` (never colored)                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Badge style             | Use status variants (`error`, `warning`, `success`, `info`) for same design; `text-[10px] shrink-0` when inline with text                                                                                                                                                                                                                                                                                                                                                                                        |
| Icon spacing            | `mr-1.5` or `gap-1.5`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Date display            | Always include DateTooltip                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Route prefetch          | All crucial data at route level                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| List/tab loading flash  | Never set `pendingComponent` on list/tab/detail routes that prefetch (it shows "Loading…" instead of keeping the current page). Match query keys exactly between loader and View - same shared constant for default limit/sort/search/filter normalization. See "Loading & Navigation" → "Why 'Loading rows…' appears".                                                                                                                                                                                          |
| Detail page (no flash)  | Loader returns data; route passes `initialData` to View; View uses `initialData` for first paint (see "Detail page: no loading flash")                                                                                                                                                                                                                                                                                                                                                                           |
| Models types            | Always `Models.*` from `@appwrite.io/console`                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Table header            | `hover:bg-transparent border-b border-border` on row, `px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider` on head                                                                                                                                                                                                                                                                                                                                                               |
| Actions column          | Never use "Actions" as title - use empty `TableHead`                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Table cells             | `px-4 py-3` on all cells (preserve special padding like `pl-6 sm:pl-8` where needed)                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Long-running progress   | One panel per scope; flat list of cards (no wrapper per type); same card style + ProgressBarRow; per-card dismiss; auto-action only on status transition to completed                                                                                                                                                                                                                                                                                                                                            |
| Row actions menu (⋯)    | `RowActionsMenuTrigger` + `DropdownMenuItem` with `MenuItemContent` / `MenuItemIcon`; same icons and ordering as the resource context menu. See "Context menu and row actions menus".                                                                                                                                                                                                                                                                                                                            |
| Delete styling          | No red text on menu/row delete actions. Red `variant="destructive"` only in delete cards, dialog confirm buttons, and bulk delete bars. See "Context menu and row actions menus" → "Destructive action styling".                                                                                                                                                                                                                                                                                                 |
| RBAC (roles)            | Use **feature check methods** from `@/lib/console-access-checks` only; never check `access.isOwner` or `access.canWrite*` directly. Use `canAccess*` from `console-rbac-loader` in route loaders. See "Role-based access control (RBAC)".                                                                                                                                                                                                                                                                        |
| Blog/changelog covers   | Min 1200px wide (Google Discover); run `bun run generate:cover-manifest` after adding covers; fix undersized with `bun run generate:content-covers`. See "Blog and changelog content (SEO / Google Discover)".                                                                                                                                                                                                                                                                                                   |
| User-facing copy (i18n) | Wrap ALL new user-facing strings in `t('...')` (`useT()` from `@/lib/i18n/translate`) and add an entry keyed by the exact English string to the matching `src/lib/i18n/dictionaries/<lang>/*.ts` file for each supported language. English inline is the source of truth. Apply each language's glossary; keep `Appwrite …` compounds and sub-brands in Latin unless that language's block says otherwise. Run `bun run i18n:audit:<lang>` before merging dictionary changes. See "Internationalization (i18n)". |

---

## Console Profiles

Profiles control which features are available based on deployment type (cloud vs self-hosted).

**Profiles:**

- **Cloud** (default): Full feature set – billing, domains, usage stats, activity, org roles, system status, account MFA, account identities, **user verification** (redirect to verify-email page after signup), **cookie banner** (locale-gated GDPR consent). **Notifications** center is off by default in both profiles.
- **Self-hosted**: Cloud-only features disabled (user verification off; signup redirects directly to console; cookie banner off; notifications off). Usage stats follow `_APP_USAGE_STATS` (on by default)

### Browser flag API for agents

`window.__vibes` is always available after hydration in development. In production,
set `VITE_CONSOLE_BROWSER_API=true` in the server environment to expose it. Unset,
false, and unrecognized values leave the global absent. This uses shared runtime
config, so changing production exposure requires a server restart and page reload,
but no rebuild. The API is available to all scripts on an enabled page.

Run these calls in the target browser page, using browser JavaScript evaluation:

```js
window.__vibes.flags.list()
window.__vibes.flags.set({ agent: true, showActivityChart: true })
window.__vibes.flags.set({ agent: false })
window.__vibes.flags.reset('agent')
window.__vibes.flags.resetAll()

window.__vibes.screenshotMode.enable()
window.__vibes.screenshotMode.disable()
window.__vibes.screenshotMode.isEnabled()
```

Screenshot mode is separate from feature flags and uses the same API exposure
setting. Its methods return the current enabled boolean. Enable and disable use
the existing screenshot-mode storage and events, updating the UI and persisting
across reloads. `flags.resetAll()` leaves screenshot mode unchanged.

`list()` and flag mutations return a record keyed by flag name, with `default`,
`override` (`null` when unset), and `effective` boolean values. All keys and values
are validated before a set request changes anything. Profile restrictions still
apply, so inspect `effective` to verify a change. Calls use the debug menu setters
and persist browser-local overrides across reloads. Reset restores configured
defaults, while setting false explicitly disables a flag. `resetAll()` clears only
feature flag overrides, preserving the selected profile and other debug settings.
Wait for the resulting UI render before interacting with an enabled feature.
These flags do not grant backend permissions. Curl cannot call this browser API.

**Env var:** `VITE_CONSOLE_PROFILE=cloud` or `VITE_CONSOLE_PROFILE=self-hosted`

**Per-feature env overrides** (optional; unset = profile default):

- `VITE_CONSOLE_USER_VERIFICATION` – `true`/`false` to force post-signup email verification
- `VITE_CONSOLE_COOKIE_BANNER` – `true`/`false` to enable/disable the cookie consent banner logic (GDPR prompt)
- `VITE_CONSOLE_BLOG_DRAFTS` – `true`/`false` to show draft blog posts (off in both profiles by default)

**Pre-launch mode** (not a profile feature; unset = off):

- `VITE_CONSOLE_PRE_LAUNCH` – locks the site so only `/init` is public (`/` redirects there). Sign-in/sign-up stay open and return to `/init` instead of the console. `true` / `1` / `enabled` turns it on.

**Console and website hosts** (unset = one host serves both):

- `VITE_CONSOLE_ORIGIN` and `VITE_WEBSITE_ORIGIN` – e.g. `https://cloud.appwrite.io` and `https://appwrite.io`. With both set to different hosts, Console routes (the `_auth`, `_protected` and `_public` groups, plus `CONSOLE_ROUTE_IDS` such as `/transfer`) load only on the Console host and website routes (`_marketing`, `/docs`, and Init's `/init` though it is a `_public` route) only on the website host; the other host answers with a 302 to the same path and query. `/`, `/debug`, `SHARED_ROUTE_IDS` (redirect-only pages and the player) and file and API routes stay on either host. A new page route outside the groups must go in `CONSOLE_ROUTE_IDS` or `SHARED_ROUTE_IDS`, or the host-split unit test fails, and guests on the Console host's `/` go to `/sign-in`. The redirect happens in the root route's `beforeLoad`, so SSR and client navigations both cross hosts (`src/lib/console-host-split.ts`); prerendered pages are skipped on the Console host so SSR decides. Keep Console links relative: the router takes them to the right host.

**Init day unlocks** (always controlled; never calendar-driven):

- Default is **post-event, no banner** (`getInitMockCurrentDayDefault()` in `src/lib/init/mock-current-day.ts` → `getInitMockDayBannerExpired()`, recap mode with all days unlocked and the org promo banner hidden).
- Advance the day from debug menu → Init → **Day** (slider: Before → Day 1–5 → After → Banner off).
- When ready for a new default for everyone, change `getInitMockCurrentDayDefault()` to the day you want unlocked.
  **Debug mode:** When debug menu is open (type `pink`, case-insensitive), use Console profile submenu to override the env-selected profile. Override is stored in localStorage and takes precedence until "Use env var" is selected.

**Feature flags:** Use `useConsoleProfile()` or `getActiveProfileFeatures()` for flags that still vary by profile or env (e.g. `features.billing`, `features.compliance`, `features.databaseBackups`, `features.databaseSpecifications`, `features.nativeDbsMongo`, `features.accountApplications`, `features.agent`, `features.cookieBanner`). Prefer adding a flag over a bare profile check: every cloud/self-hosted difference should be a row in the debug Compare profiles table. Cloud-only surfaces that shipped during Init (domains, marketplace, firewall, storage S3, OAuth2 server, OAuth apps, dedicated/product/native Postgres and MySQL databases) no longer have profile flags; gate them with `isCloudProfile()` from `@/lib/console-profiles` or helpers such as `isCloudDedicatedDatabasesEnabled()` from `@/lib/database-routes`.

**Feature-driven keys:** Each remaining flag must map to a single, specific feature. Do not use generic or grouped flags (e.g. `orgCloudSettings`, `databaseCloudFeatures`). Split into explicit flags per feature (e.g. `compliance`, `orgApiKeys` for org settings; `databaseBackups`, `databasePitrRestore`, `nativeDbsMongo` for database).

---

## Role-based access control (RBAC)

Access is driven by **organization roles and scopes** when the Console profile has `orgRoles: true` (e.g. cloud). When `orgRoles` is false (e.g. self-hosted), all users are treated as having full access. Use the same patterns everywhere so screens and components stay consistent.

### When RBAC applies

- **Profile**: Check `features.orgRoles` from `useConsoleProfile()` or `getActiveProfileFeatures()`. If `false`, do not gate by role/scope; show everything.
- **Context**: For **project** screens use the project’s organization (`project.teamId`). For **organization** screens use `orgId`. Resolve scopes for that organization via `useOrganizationScopes(orgIdOrTeamId)` or loader helpers in `console-rbac-loader.ts`.

### Key files and hooks

| File / hook                             | Purpose                                                                                                                                                          |
| --------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/lib/console-roles.ts`              | `ConsoleAccess` type, `deriveAccessFromRolesScopes`, `FULL_ACCESS` when roles disabled                                                                           |
| `src/lib/console-access-checks.ts`      | **Single source of truth** for all permission checks. Use these functions in UI and routes; **never** check `access.isOwner`, `access.canWrite*`, etc. directly. |
| `src/lib/console-rbac-loader.ts`        | Async `canAccess*` helpers for **route loaders** (delegate to `console-access-checks` internally)                                                                |
| `useOrganizationScopes(organizationId)` | Returns `{ access: ConsoleAccess, ... }`; pass `access` and `features` into functions from `console-access-checks`                                               |
| `useProject(projectId)`                 | Returns `project` (includes `teamId`) so you can pass `project?.teamId` to `useOrganizationScopes`                                                               |
| `useConsoleProfile()`                   | Returns `features`; pass to `console-access-checks` functions that need `orgRoles` or other flags                                                                |

### Rules

1. **Use feature check methods only**  
   **Never** read `access.isOwner`, `access.isDeveloper`, `access.canWrite*`, or `access.canSee*` directly in components or routes. Always use a function from `@/lib/console-access-checks` (e.g. `canShowBucketSecuritySettings(access, features)`, `canCreateProject(access, features)`). This keeps rules reusable, consistent, and maintainable.

2. **Components (UI)**  
   Use `useOrganizationScopes(project?.teamId)` or `useOrganizationScopes(orgId)` and `useConsoleProfile()`. Call the appropriate check from `console-access-checks` (e.g. `showSecuritySettings = canShowBucketSecuritySettings(access, features)`), then:
   - Filter **tabs** (e.g. hide Security/Settings/Variables when `!showSecuritySettings`)
   - **Disable** create buttons with a tooltip using `!canCreateX(access, features)` and a permission message
   - Hide or show **sidebar** items (e.g. `canSeeProjectNavItem`, `canShowProjectSettings`, `canShowConnectSection`), **Command Center** commands, org **tabs** (e.g. `canShowOrgDomainsTab`, `canShowOrgSettingsTab`)

3. **Route loaders (blocking access)**  
   For Security, Settings, Variables, or other write-only pages, use the **loader** so unauthorized users never see the page. Import the matching helper from `@/lib/console-rbac-loader` and redirect when `!canAccess`:
   - Project resources: `canAccessDatabaseSecuritySettings`, `canAccessProjectSettings`, `canAccessAuthSecuritySettings`, `canAccessBucketSecuritySettings`, `canAccessFunctionSecuritySettings`, `canAccessSiteSettings`, `canAccessTopicSettings`
   - Organization: `canAccessOrganizationSettings` (owner-only org settings), `canAccessOrganizationDomains` (owner or developer)

4. **Redirect from disallowed tabs**  
   In the same view that builds the tabs, add a `useEffect`: if the user is on a tab they’re not allowed (e.g. `activeTab === 'security' && !showSecuritySettings`), navigate to a safe tab (e.g. first tab or list).

5. **Command Center and global nav**  
   Use the same `console-access-checks` functions (e.g. `canShowProjectSettings`, `canShowConnectSection`, `canCreateBucket`) to hide or disable navigation/create commands and filter the keyboard-shortcuts reference.

6. **Adding new checks**  
   When you need a new permission rule, add a single function in `console-access-checks.ts` (and use it in loaders via `console-rbac-loader` if a route must be blocked). Do not scatter role/scope logic in components.

### Examples

**1. Hiding tabs on a detail page (e.g. bucket Security/Settings)**

```tsx
import { canShowBucketSecuritySettings } from '@/lib/console-access-checks'

const { project } = useProject(projectId)
const { features } = useConsoleProfile()
const { access } = useOrganizationScopes(project?.teamId)
const showSecuritySettings = canShowBucketSecuritySettings(access, features)

const tabs = useMemo(() => [
  { id: 'files', label: 'Files', to: '...', params: { ... } },
  ...(showSecuritySettings
    ? [
        { id: 'security', label: 'Security', to: '...', params: { ... } },
        { id: 'settings', label: 'Settings', to: '...', params: { ... } },
      ]
    : []),
], [projectId, bucketId, showSecuritySettings])
```

**2. Redirect when user is on a tab they can’t access**

```tsx
useEffect(() => {
  if (showSecuritySettings || !projectId || !bucketId) return
  if (activeTab === 'security' || activeTab === 'settings') {
    navigate({
      to: '/projects/$projectId/storage/$bucketId',
      params: { projectId, bucketId },
      replace: true,
    })
  }
}, [showSecuritySettings, activeTab, projectId, bucketId, navigate])
```

**3. Route loader: block Security/Settings page**

```tsx
import { canAccessBucketSecuritySettings } from '@/lib/console-rbac-loader'

loader: async ({ params, context }) => {
  if (typeof window === 'undefined') return
  const { projectId, bucketId } = params
  const { queryClient } = context
  if (!projectId || !bucketId) return
  const canAccess = await canAccessBucketSecuritySettings(queryClient, projectId)
  if (!canAccess) {
    throw redirect({ to: '/projects/$projectId/storage/$bucketId', params: { projectId, bucketId }, replace: true })
  }
},
```

**4. Disable create button with tooltip (ServiceHeader / list view)**

```tsx
import { canCreateBucket } from '@/lib/console-access-checks'

const noCreatePermission = !canCreateBucket(access, features)
const createPermissionTooltip = noCreatePermission ? "You don't have permission to create buckets." : undefined

<ServiceHeader
  createLabel="Create bucket"
  onCreate={handleCreate}
  createDisabled={noCreatePermission}
  createDisabledTooltip={createPermissionTooltip}
  ...
/>
```

**5. Command Center: hide or disable by access**

Use `console-access-checks` (e.g. `canShowProjectSettings`, `canShowConnectSection`, `canShowOrgDomainsTab`, `canCreateBucket`) so navigation and create commands are filtered by the same rules as the rest of the app.

### Mapping: screen/component type → what to use

| Screen / component type                                 | Where to gate                            | What to use                                                                                                                                                                       |
| ------------------------------------------------------- | ---------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Service detail tabs (Security, Settings, Variables)     | View that renders `ServiceHeader` + tabs | `canShowXSecuritySettings(access, features)` or `canShowTopicSettingsTab` etc.; filter tabs, add redirect `useEffect`                                                             |
| Security/Settings/Variables **route** (URL)             | Route file                               | `canAccess*` from `console-rbac-loader` in **loader**; `throw redirect(...)` if `!canAccess`                                                                                      |
| Create buttons (list, header, dialogs)                  | Same view as list/header                 | `!canCreateX(access, features)`; set `createDisabled` and `createDisabledTooltip` (prefer disable + tooltip over hiding)                                                          |
| Sidebar (project Settings, Connect, Get started)        | Layout/sidebar component                 | `canShowProjectSettings`, `canShowConnectSection`, `canShowGetStartedSection`, `canSeeProjectNavItem` from `console-access-checks`                                                |
| Command Center (nav, create, org)                       | CommandCenter.tsx                        | Same `console-access-checks` functions; hide or disable commands and shortcuts accordingly                                                                                        |
| Org overview (tabs, invite, Domains, Settings sub-tabs) | Org overview View                        | `canShowOrgDomainsTab`, `canShowOrgSettingsTab`, `canAccessOrgSettings*`, `getFirstAllowedOrgSettingsPath`, `canInviteOrgMember`, `canCreateProject` from `console-access-checks` |

### Adding a new gated area

1. **New project resource (e.g. “X” with Security/Settings)**
   - In **console-access-checks.ts**: add e.g. `canShowXSecuritySettings(access, features)` using `whenOrgRoles(access, features, access.canWriteX)`. In **console-rbac-loader.ts**: add `canAccessXSecuritySettings(queryClient, projectId)` that gets access and returns `canShowXSecuritySettings(access, getActiveProfileFeatures())`.
   - In **route loaders** for `.../security` and `.../settings`: call that helper and `throw redirect` when `!canAccess`.
   - In the **detail View**: use `showSecuritySettings = canShowXSecuritySettings(access, features)`; filter tabs and add redirect `useEffect`.

2. **New org-level area (e.g. “Y” for owner and developer)**
   - In **console-access-checks.ts**: add e.g. `canShowOrgYTab(access, features)` or `canAccessOrgY(access, features)`.
   - If a route must be blocked: add `canAccessOrganizationY` in console-rbac-loader that uses the new check; use it in the route loader.
   - In the org View: show the tab or nav item using the new check; redirect from the sub-route when the user lands without access (e.g. `getFirstAllowedOrgSettingsPath` for settings).

---

## Product Analytics

Product analytics uses Plausible and must stay privacy-friendly. Most interaction tracking is automatic through `useGlobalAnalyticsTracker` in the root.

### Rules

- **Use the shared helper**: Import `useAnalytics` from `@/hooks/use-analytics` in components, or use `trackEvent` / `trackPageView` from `@/lib/analytics` outside React.
- **Use automatic tracking by default**: `useGlobalAnalyticsTracker` in the root tracks links, buttons, menu items, tabs, non-text controls, form submits, and dialog open/close events across the app.
- **Name important controls via the action catalog**: Do not derive event names from visible text, aria-labels, or tooltips (those often include project/org/resource names). For specific, low-cardinality names, add a key to `ANALYTICS_ACTIONS` in `src/lib/analytics-actions.ts` and spread `analyticsAttrs('your-action')` on the control. Unknown `data-analytics` values are ignored.
- **Never send raw IDs or user-entered values**: Do not send project IDs, organization IDs, resource IDs, names, emails, domains, search terms, query strings, or full URLs. Never put those values in event names either.
- **Console uses route templates, public pages use real paths**: Page views and events on console, account, and auth routes use sanitized route templates such as `/projects/$projectId/databases/$databaseId` (never concrete IDs). Public-facing pages (marketing, docs, blog, changelog, integrations, and their `.md`/llms exports) report the full concrete pathname so per-page traffic is visible in Plausible. `getAnalyticsRoutePath` in `src/lib/analytics.ts` applies this split automatically based on the surface.
- **Keep manual tracking low-cardinality**: Manual event props should be booleans, counts, fixed enums, route templates, resource types, steps, results, or error names. Avoid labels or arbitrary strings from the UI.
- **Track important outcomes manually**: For create/update/delete flows, track success and API failure when automatic form/click tracking is not enough.
- **Avoid duplicates**: When a component has richer explicit tracking for a click or form, add `data-analytics-track="manual"` to the generic DOM element so the root tracker skips it.
- **Say what opened a page**: the root tracker remembers every click (the catalog id, or `untagged` for a control without one) and every back/forward step (`history`), newest first, so a page can report its `source` (the upgrade page does). A control tracked by hand that opens a page, such as a toast action, calls `rememberAnalyticsAction('<its-id>')` in its handler.

### Automatic event names

1. If the clicked element (or a close ancestor) has `data-analytics` matching a key in `ANALYTICS_ACTIONS`, use that catalog event name (e.g. `Project Switcher Clicked`).
2. Otherwise use a fixed base name from the control role: `Button Clicked`, `Menu Item Clicked`, `Control Changed`, `Tab Changed`, `Navigation Clicked`, or `External Link Opened`.

Example:

```tsx
import { analyticsAttrs } from '@/lib/analytics-actions'
;<button {...analyticsAttrs('project-switcher')} type="button">
  {/* trigger content may include the project name; event name stays fixed */}
</button>
```

Put `data-analytics` on the interactive control itself, not a broad layout wrapper, so nested actions do not inherit the wrong name.

For list/service create buttons, pass `createAnalyticsAction` to `ServiceHeader` (e.g. `createAnalyticsAction="create-database"`).

### Manual tracking

Use manual tracking only for outcomes and flows that generic interaction tracking cannot explain. Common event names:

- `Form Validation Failed`
- `Resource Created`
- `Resource Creation Failed`
- `Resource Deleted` (account and organization deletion, with the fixed `reason` from `DELETION_REASONS`)
- `Error Shown`
- `Experiment Exposed`: once per session when an account (or, for a `unit: 'visitor'` test, a guest) can see a running A/B test. Props: `action` (`experiment-exposed`), `experiment`, `variant`. Tests live in `AB_TESTS` (`src/lib/ab-tests.ts`); Debug → A/B tests lists them and picks a variant for this browser. Visitor tests (the homepage hero, `HOME_HERO_TEST`, and its products section, `HOME_PRODUCTS_TEST`) pick at random on a guest's first view and keep it in the `ab_<test id>` cookie (`src/lib/ab-test-visitor.ts`); crawlers and agents always get control. While the homepage is open every event it sends carries `experiment` and `variant` for the hero test and `products_variant` for the products section test, and an account created in the last day saves the cookie's variants in its prefs under `console.abTests` (a JSON string of test id to variant), which the test's report reads
- `Project Activated`: a project the Console saw idle received its first non-Console request in this session (the project activation bar). Props: `via` (`sdk` for a `client.ping()`, `mcp` for Appwrite MCP, `request` for anything else), `cta` (the bar's last button used first: `sdk`, `mcp`, `prompt` for the copied MCP prompt, or `none`)
- `Project Activation Bar Shown`: the activation bar's waiting state was on screen, once per project per page load. Props: `age` (time since the project was created: `under-1h`, `under-1d`, `under-7d`, `over-7d`), `mcpConnected` (the MCP button read Copy MCP prompt). The bar's buttons use catalog clicks: `Project Activation SDK Connect Clicked`, `Project Activation MCP Connect Clicked`, `Project Activation MCP Prompt Copied`, `Project Activation Snoozed`, `Project Activation Dismissed`
- `Project Activation MCP Connected`: a coding agent signed in to Appwrite MCP while the activation bar was on screen. Props: `cta` (the bar's last button used: `sdk`, `mcp`, `prompt`, or `none`)
- `Project Activation Prompt Copy Failed`: the browser refused to put the MCP prompt on the clipboard
- `Wizard Opened`
- `Wizard Option Selected`
- `Overview Quick Start Clicked`, `Overview Resource Create Clicked`, `Overview Resource Opened`, `Overview Resource View All Clicked`: project dashboard cards. Props: `resource` (service id), `placement` (`header`, `filler`, `empty-card`), `action`, `option` (quick start id such as `postgres`, `git-import`, `node`)

If you add a new reusable manual event name, update `AnalyticsEventName` in `src/lib/analytics.ts` and this section. For click instrumentation of a specific control, prefer a new `ANALYTICS_ACTIONS` entry instead.

### Tracking opt-outs

Use attributes only to opt out of automatic tracking:

- `data-analytics-track="manual"`: skip automatic tracking because the component tracks explicitly.
- `data-analytics-track="false"`: skip tracking entirely for this element subtree.

---

## Team and user preferences (key-value format)

Console uses **team** (organization) and **user** (account) preferences to store small key-value settings. Use a consistent, extendable format so new features can add keys without collisions.

### Key format

- **Pattern**: `console.<feature>.<optionalSubKey>`
- **Examples**: `console.pinnedProjectIds`, `console.sidebarCollapsed`, `console.databases.adminNavCollapsed`, `organization` (preferred org on account prefs), `console.videos.createSource` (`upload`, `storage`, or `demo`; account-wide create-video source tab, not per project).
- **Scope**: Team prefs are per organization (`sdk.forConsole.teams.get/updatePrefs` with `teamId`). User/account prefs are per user (`sdk.forConsole.account.updatePrefs`).

### Value format

- **Type**: String. For complex data (e.g. arrays, objects), store a **JSON string** and parse when reading.
- **Example**: Pinned project IDs → key `console.pinnedProjectIds`, value `["projectId1","projectId2"]`.

### Reading and writing

- **Team**: `const team = await sdk.forConsole.teams.get({ teamId })` → `team.prefs` is `Record<string, unknown>`. Merge your key into `prefs` and call `sdk.forConsole.teams.updatePrefs({ teamId, prefs })`.
- **User**: Same idea with `sdk.forConsole.account.get()` / `account.prefs` and `sdk.forConsole.account.updatePrefs({ prefs })`.

### Adding a new setting

1. Define the key (and max length/format) in code (e.g. `src/lib/user-prefs-keys.ts` or `src/lib/team-prefs-keys.ts`).
2. Provide `parse*` / `build*` helpers that read from `prefs[key]` and return a merged `prefs` object for updates.
3. Register the key in `src/lib/prefs-catalog.ts` (`PREFS_CATALOG`) with scope, description, and category so the debug Prefs panel can classify it as known (green) vs unknown (red).
4. Document the key in this section if it is a shared convention (e.g. `console.pinnedProjectIds`).

**Cloud flags**: Cloud's `task-manage-flags` writes `flags-<name>: true` to team or account prefs. The console reads `flags-passkeys` (see `USER_PREFS_KEY_PASSKEYS_FLAG`) from the signed-in user's prefs to show passkeys (project settings and the account's own passkeys), only on the Cloud profile. It hides UI only; the server does not gate on it.

**Catalog**: `src/lib/prefs-catalog.ts` is the single enumeration of managed account/team preference keys. Exact keys and dynamic prefixes (e.g. `console.savedFilters.<scope>`) both belong there. The debug menu Prefs structured view reads from this catalog.

### User prefs: saved filter presets

- **Key**: `console.savedFilters.<scope>` (e.g. `console.savedFilters.sites`, `console.savedFilters.storage.files.<bucketId>`). Scope identifies the list view and, when the list structure is unique per resource, includes resource type and id.
- **Value**: JSON string of `SavedFilter[]` (`{ id, name, query }`). `query` is the same encoded format as the URL `query` param (compact filter keys).
- **Storage**: Account (user) prefs via `sdk.forConsole.account.updatePrefs`. See `src/lib/user-prefs-keys.ts` and `useSavedFilters` in `src/lib/react-query/hooks/auth.ts`.

**Scope convention:**

- **Shared** (same structure for all items in the view): use a fixed scope so filters are shared across the list.
  - Examples: `sites`, `auth.users`, `auth.teams`, `storage.buckets`, `functions`, `databases`, `organizations.domains`, `organizations.domains.records`, `sites.deployments`, `sites.logs`, `sites.domains`, `functions.deployments`, `functions.executions`, `functions.domains`.
- **Per resource** (unique structure per resource): include resource type and id in the scope so each resource has its own saved filters.
  - Examples: `databases.rows.<databaseId>.<tableId>`, `databases.columns.<databaseId>.<tableId>`, `databases.indexes.<databaseId>.<tableId>` (each table has its own columns/attributes).
  - Files use shared scope `storage.files` (same filter structure across buckets).

---

## Internationalization (i18n)

All user-facing copy in the app and website is translatable. **English is the only source of truth**; other languages are translated from English. Blog content, changelog content, docs content, and legal document bodies are **not** translated.

### Architecture (two layers)

1. **Structured catalog** (`src/lib/i18n/messages/en.ts` + `<lang>.ts` per language): typed nested catalogs for the global shell (header, footer, sidebar, home page, product navigation). Access via `useI18n().catalog`. Use this only for shell-level copy that benefits from a typed structure. <!-- pragma: allowlist secret -->
2. **`t()` API** (`src/lib/i18n/translate.ts`) - the default for everything else:
   - Components keep their English copy **inline** as the source of truth, wrapped in `t('...')`.
   - `useT()` is a React hook returning `t(text) => string`; call it at the top level of function components only.
   - `translate(text)` is the non-React variant for utilities (e.g. toast/error formatting in `src/lib/utils/error-formatting.ts`).
   - Translations live in per-domain dictionaries at `src/lib/i18n/dictionaries/<lang>/*.ts`, keyed by the **exact English string**. Unknown strings fall back to English, so partial coverage never breaks the UI.

Language selection: debug menu (type `pink`, case-insensitive) → Settings → Language. RTL languages (e.g. Hebrew) auto-enable the matching page direction. `src/lib/i18n/active-language.ts` resolves the active language outside React.

### Debug menu (English + LTR only)

The debug menu (`src/components/global/providers/DebugMenu.tsx` and its `DebugMenu*Panel` subcomponents) is **developer tooling**, not product UI. It must **always** stay **English** and **LTR**, even when the rest of the app is localized and RTL.

- **Do not translate** debug menu labels, descriptions, tooltips, or panel copy. Keep English strings inline; never wrap them in `t()` or add them to per-language dictionaries.
- **Do not override** `app.debugMenu` in non-English catalogs. English strings live in `en.ts` only; `DebugMenu` reads them via `getEnglishCatalog()`, not `useI18n().catalog`.
- **Force isolation**: the debug menu root and popover use `dir="ltr"` and `lang="en"` so page-level RTL does not mirror the menu.
- **New languages**: wire language options in `DebugMenu.tsx` with English copy only. Do not add debug menu entries to per-language dictionaries.

**SDK locale**: `src/lib/appwrite/sdk.ts` calls `client.setLocale(activeLanguage)` on all clients and re-applies it on language change, so server-provided content matches the UI language. Keep this wiring intact when touching SDK client creation. <!-- pragma: allowlist secret -->

### Adding new copy (required workflow)

1. Write the English copy inline and wrap it: `{t('Create bucket')}`, `placeholder={t('Search files...')}`, `toast.success(t('Bucket created'))`.
2. Add an entry to the **matching domain dictionary** for each supported language (`databases.ts`, `sites.ts`, `functions.ts`, `auth-storage.ts`, `project-misc.ts`, `organizations.ts`, `account-global.ts`, `shared-ui.ts`, `marketing.ts`, etc. under `dictionaries/<lang>/`). The key must match the wrapped English string **character for character**. No duplicate keys within a file (TS error).
3. For module-level constant arrays with labels, do NOT move them into the catalog - wrap at the render site (`{t(item.label)}`) and add each possible value to the dictionary.
4. Components that render user-facing text props (title, description, label, emptyMessage) should wrap them at the render site (`{t(title)}`); unknown strings pass through, so this gives free coverage for all callers.

### What NOT to wrap

Code snippets/samples, URLs, IDs, CSS classes, query keys, analytics event names, `console.*` messages, values sent to APIs, enum values used in logic, SQL keywords (CHECK, GROUP BY), cron expressions, HTTP methods, file extensions, MIME types, keyboard key names, date format strings, mock/sample data (person names like "John Doe", company names like "Acme"), terminal output that mimics real CLI output, **the debug menu and all DebugMenu panels** (see "Debug menu (English + LTR only)"), and **dynamic API error messages** (translate only static fallback copy). <!-- pragma: allowlist secret -->

### Interpolated strings

Never produce broken grammar by naive word-splitting. Either:

- Split at natural sentence boundaries into full translatable segments,
- Reword so the dynamic value sits between complete segments (`{t('Delete')} "{name}"? {t('This action cannot be undone.')}`),
- Or leave the string in English. Broken sentences are worse than English fallbacks.

When sentences are assembled from fragments, read the composed sentence end to end in the target language's reading direction (e.g. RTL for Hebrew, Arabic).

### One key, one meaning (context collisions)

Each language's dictionaries are merged into a single map, so an English key can only have **one** translation app-wide. If the same English word is used with two meanings (e.g. `State` = US state vs process state, `Check` = verb vs SQL keyword, `Timeout` = status vs setting):

1. Prefer rewording the **English source** to be unambiguous (e.g. `State` → `Connection state` for the Postgres label). This improves the English too.
2. Unwrap strings that should never have been translated (SQL keywords, code).
3. Never solve a collision by giving the shared key a compromise translation that is wrong in one of the contexts.

When two dictionaries define the same key, the merge order in the language's `dictionaries/<lang>/index.ts` decides the winner - keep values for shared keys **identical across files** so the result is deterministic.

### Product names

Appwrite product names follow two rules depending on whether the English source includes the `Appwrite` brand prefix:

| English source                                             | Rule                                                            | Example                                                                  |
| ---------------------------------------------------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------ |
| `Appwrite …` compound                                      | Keep the **full string** in Latin script in every language      | `Appwrite Network` stays `Appwrite Network`                              |
| Standalone product name (nav, tabs, menus, section titles) | **Translate** using that language's standalone product glossary | `Sites` → Hebrew `אתרים`; French would use that language's glossary form |
| Sub-brand proper nouns                                     | Always Latin, regardless of language or context                 | TablesDB, Command Center, Magic URL                                      |
| Generic usage in sentences                                 | Natural phrasing in the target language                         | "your databases" → natural possessive/plural in that language            |

When the same product word appears both standalone and inside an `Appwrite …` compound, they are **different translation keys** (`Sites` vs `Appwrite Sites`). Never reuse a standalone translation inside a branded compound string.

If a standalone product name collides with a generic English word (`Network`, `Storage`), reword the English source to disambiguate (see "One key, one meaning") rather than picking a compromise translation.

### Translation quality workflow (every language, every batch)

Follow this process whenever adding or updating translations:

1. **Read the render site first.** A one-word key can be a status badge, a button, a column header, or a chart label - grep the key in `src/components` and read the surrounding JSX before translating. Never translate from the key alone.
2. **Apply the language's glossary** (see the per-language **Language: X** sections below). Branded compound names, sub-brand proper nouns, and glossary terms are non-negotiable; do not invent alternatives. Standalone product names in menus use that language's glossary forms.
3. **Translate meaning, not words.** No literal calques; write what a native product team at a major tech company would ship. If a natural translation needs restructuring the sentence, restructure it.
4. **Respect target-language grammar** (agreement, formality, plural rules, etc.) for the noun or action the string describes; prefer neutral wording when gender is ambiguous.
5. **Re-read assembled sentences.** When copy is built from fragments plus dynamic values, compose the final sentence mentally (in the language's reading direction) and confirm it flows.
6. **Verify coverage before finishing**: bundle the merged dictionary (`esbuild src/lib/i18n/dictionaries/<lang>/index.ts --bundle`) and diff its keys against all `t('...')` literals in `src` - missing count must be 0. Then run the dev server, switch language in the debug menu, and spot-check the touched screens.
7. **Run the language quality audit**: `bun run i18n:audit:<lang>` (e.g. `i18n:audit:he` for Hebrew). Fix every reported issue before merging. Each supported language should have its own audit script; add one when onboarding a new language.

### Avoid awkward translations (anti-calque guide)

Translate **meaning and domain terminology**, not English words one-by-one. If a native speaker of the target language would pause at the phrasing, rewrite it.

**Process (every batch, every language):**

1. **Grep the English key in `src/components`** and read the UI context (badge, title, FAQ answer, settings label) before translating.
2. **Map the English term to the domain concept** using that language's glossary (see its "Language: X" block). Do not invent literal translations for established dev terms unless the glossary says to localize them.
3. **Read the full translated sentence** in the target language's natural reading direction. If it stumbles, restructure the sentence; do not patch single words.
4. **Run `bun run i18n:audit:<lang>`** and fix all hits. Extend that language's audit script when you discover a new recurring mistake.

**Cross-language pitfalls** (watch in every language; each language block documents local forms):

| English concept                 | Pitfall                                                      | What to do instead                                                                                                    |
| ------------------------------- | ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------- |
| social login / Social providers | Literal "social" + "login" calque (sounds like social media) | Use the domain term: OAuth, identity providers, or the glossary form for that language                                |
| multi-tenancy / tenant          | Literal "tenant" as renter/resident                          | Model as customers, organizations, or workspaces; keep `Multi-tenancy` as a label if the locale uses the English term |
| Credentials (DB, API, S3)       | Same word as user login/password                             | Distinguish access credentials from auth sign-in copy (glossary per language)                                         |
| Credentials (auth password/MFA) | Same word as API keys                                        | Use auth-specific phrasing (e.g. account security, verification)                                                      |
| encryption at rest              | Word-for-word "at rest"                                      | Use the established security phrasing in that language                                                                |
| Execution (function run)        | Same word as session or generic "run"                        | Use the Functions glossary term (e.g. execution / invocation), not session wording                                    |
| Please (UI copy)                | Over-formal filler                                           | Drop or use direct imperative; follow that language's voice/register rules                                            |
| Scale (growth)                  | Translating the product name "Scale" like growth             | Plan name `Scale` stays Latin; growth/scaling uses natural phrasing, not a borrowed English calque                    |

**Terms that usually stay in Latin script** (unless a language block explicitly localizes them):

- Brand: `Appwrite` and all `Appwrite …` compounds
- Sub-brands: TablesDB, DocumentsDB, VectorsDB, Magic URL, Command Center, and similar proper nouns
- Widely kept in English in developer UIs: API, SDK, CLI, OAuth, MFA, TOTP, JWT, SSR, webhook, endpoint, Cron, Git, and framework/runtime names

**Homographs:** English "social" in auth (social login) vs social media (OG preview, example apps) are different concepts. Translate each from context, not from the shared English word.

**Per-language audit scripts:**

- Path: `scripts/i18n-audit-<lang>.ts`
- npm script: `i18n:audit:<lang>` in `package.json`
- Rules: forbidden glossary substitutions, known calque regexes, context-sensitive key filters
- Document the rules in that language's **Language: X** block so translators and agents know why each rule exists

When adding `dictionaries/<lang>/`, write the **Language: X** block first (glossary, voice, calques, audit command), then translate, then run coverage + audit before merging.

---

### Language: English (`en`) - source of truth

English is not translated; it IS the source. Rules for writing it:

- Write final, product-quality copy inline in components (it ships as-is and is the translation key).
- Sentence case for titles and buttons; "Update" not "Edit"; no em dashes (use period, comma, colon, or parentheses).
- Keys must be **unambiguous**: if the same word would mean two different things in two places, reword one of them (see "One key, one meaning").
- Never change an existing English string casually - it orphans every translation of that key. When you do change one, update the key in every `dictionaries/*/` file that has it.
- Shell copy lives in the structured catalog `src/lib/i18n/messages/en.ts`; everything else inline with `t()`. <!-- pragma: allowlist secret -->

### Language: Hebrew (`he`)

- **Files**: structured catalog `src/lib/i18n/messages/he.ts`; dictionaries `src/lib/i18n/dictionaries/he/*.ts` (merged in `dictionaries/he/index.ts`). <!-- pragma: allowlist secret -->
- **Audit**: `bun run i18n:audit:he` (`scripts/i18n-audit-he.ts`)
- **Direction**: RTL. Selecting Hebrew auto-enables the RTL page direction; verify fragment-assembled sentences read correctly right-to-left.
- **Keep in English (Latin script)**:
  - **Brand name**: `Appwrite` always stays Latin.
  - **Branded compound names** (include the `Appwrite` prefix): `Appwrite Cloud`, `Appwrite Network`, `Appwrite Sites`, and any other `Appwrite …` product title. Keep the full string in Latin; do not translate the product word after `Appwrite`.
  - **Sub-brand and feature proper nouns** (regardless of context): TablesDB, DocumentsDB, VectorsDB, Magic URL, Email OTP, Command Center, AI Arena, Agent Skills, Advisor, Explorer, Distribution, Firewall, Presences, and plan names (Free, Pro, Scale, Enterprise).
  - **Technical terms** Israeli developers keep in English: API, SDK, CLI, OAuth, MFA, TOTP, JWT, SSR, CSR, CDN, DNS, TLS, WAF, DDoS, REST, GraphQL, Webhook, Endpoint, Serverless, Cron, Git, Branch, Build, Timeout, SQL, JSON, CSV, framework and runtime names.
- **Standalone product names (translate in menus and titles)**: When the English source is just the product name with no `Appwrite` prefix (sidebar nav, service tabs, section titles, command-center labels), translate using the glossary forms below. In running copy and descriptions, prefer natural Hebrew phrasing ("מסדי הנתונים שלכם" for "your databases") even when the standalone nav label uses the shorter glossary form.
- **Glossary (do not deviate)**:
  - **Standalone product names**: Auth = 'אימות', Databases = 'מסדי נתונים', Storage = 'אחסון', Functions = 'פונקציות', Messaging = 'הודעות', Sites = 'אתרים', Realtime = 'Realtime'.
  - **Other terms**: Bucket = 'באקט' (never 'דלי'), Session = 'סשן' (never 'הפעלות'), Token = 'טוקן' (never 'אסימון'), Logs = 'לוגים' (never 'יומנים'), Deployment = 'פריסה', Migrations = 'מיגרציות', Certificate = 'תעודה', Expired = 'פג תוקף', Timeout = 'Timeout' or 'חריגת זמן' (never 'פג תוקף'), Production = 'פרודקשן', Scale (growth) = 'צמיחה'/'קנה מידה' (never 'סקייל'), Members = 'חברים', Billing = 'חיוב', 'Open in new tab' = 'פתיחה בכרטיסייה חדשה'.
- **Statuses**: standard Hebrew status words - נכשל, מוכן, בעיבוד, בבנייה, פעיל, בוטל.
- **Filter operators**: standard Hebrew filter UI - 'שווה ל-', 'שונה מ-', 'מכיל', 'מתחיל ב-', 'ריק'/'אינו ריק'.
- **Voice and register**: address users in plural (בחרו, נסו שוב, הזינו); buttons use nominal form (יצירת פרויקט, מחיקה, שמירה, ביטול, עדכון); drop 'אנא' from validation copy; confident, concise product Hebrew - never literal calques (bad: 'הצפנה במנוחה' for "at rest"; good: 'הצפנה במצב מנוחה').
- **Grammatical gender**: match the noun the string describes (table = feminine: 'נמחקה'; database = masculine: 'נמחק').
- No em dashes, no niqqud.

**Hebrew anti-calque reference** (enforced by `i18n:audit:he`):

| English                  | Never use        | Use instead                               |
| ------------------------ | ---------------- | ----------------------------------------- |
| Logs                     | יומנים           | לוגים                                     |
| Token                    | אסימון           | טוקן                                      |
| Session                  | הפעלות           | סשן / סשנים                               |
| Bucket                   | דלי              | באקט                                      |
| Scale (growth)           | סקייל / סקיילינג | צמיחה / קנה מידה                          |
| Execution (function run) | הפעלה / הפעלות   | הרצה / הרצות                              |
| Please (UI copy)         | אנא              | (drop; start with verb: אשרו, פנו, הזינו) |

| English concept                 | Awkward calque                      | Natural Hebrew                                                        |
| ------------------------------- | ----------------------------------- | --------------------------------------------------------------------- |
| social login / Social providers | התחברות חברתית, ספקי התחברות חברתית | OAuth, ספקי OAuth                                                     |
| multi-tenancy / tenant          | ריבוי דיירים, דייר, לדייר           | Multi-tenancy (label), ריבוי לקוחות, ללקוח / לארגון, בידוד בין לקוחות |
| Credentials (DB, API, S3)       | פרטי התחברות                        | פרטי גישה                                                             |
| Credentials (auth password/MFA) | פרטי התחברות                        | פרטי אימות                                                            |
| OAuth provider setup            | פרטי התחברות                        | פרטי OAuth                                                            |
| second sign-in method (MFA)     | שיטת התחברות שנייה                  | אימות דו-שלבי                                                         |
| encryption at rest              | הצפנה במנוחה                        | הצפנה במצב מנוחה                                                      |
| sign in / sign up (auth pages)  | (varies)                            | התחברות / הרשמה are fine; do not use התחברות for API credentials      |

**When "social" is correct in Hebrew:** social **media** examples, OG **social preview**, marketing **Social** category → רשתות חברתיות is fine. Auth **social login** must not become התחברות חברתית.

### Language: Japanese (`ja`)

- **Files**: structured catalog `src/lib/i18n/messages/ja.ts`; dictionaries `src/lib/i18n/dictionaries/ja/*.ts` (merged in `dictionaries/ja/index.ts`). <!-- pragma: allowlist secret -->
- **Audit**: `bun run i18n:audit:ja` (`scripts/i18n-audit-ja.ts`)
- **Direction**: LTR (default). Selecting Japanese in the debug menu keeps LTR unless page direction is overridden manually.
- **Keep in English (Latin script)**:
  - **Brand name**: `Appwrite` always stays Latin.
  - **Branded compound names**: `Appwrite Cloud`, `Appwrite Network`, `Appwrite Sites`, and any other `Appwrite …` product title.
  - **Sub-brand and feature proper nouns**: TablesDB, DocumentsDB, VectorsDB, Magic URL, Email OTP, Command Center, AI Arena, Agent Skills, Advisor, Explorer, Distribution, Firewall, Presences, and plan names (Free, Pro, Scale, Enterprise).
  - **Technical terms** commonly kept in English in Japanese developer UIs: API, SDK, CLI, OAuth, MFA, TOTP, JWT, SSR, CSR, CDN, DNS, TLS, WAF, DDoS, REST, GraphQL, Webhook, Endpoint, Serverless, Cron, Git, Branch, Build, Timeout, SQL, JSON, CSV, framework and runtime names.
- **Standalone product names (translate in menus and titles)**: Auth = '認証', Databases = 'データベース', Storage = 'ストレージ', Functions = 'Functions', Messaging = 'メッセージング', Sites = 'サイト', Realtime = 'Realtime'.
- **Glossary (do not deviate)**:
  - **Other terms**: Bucket = 'バケット', Session = 'セッション', Token = 'トークン', Logs = 'ログ', Deployment = 'デプロイ', Migrations = 'マイグレーション', Certificate = '証明書', Expired = '期限切れ', Timeout = 'タイムアウト', Production = '本番', Members = 'メンバー', Billing = '請求', 'Open in new tab' = '新しいタブで開く'.
- **Relative time**: `Ago relative time` = '前', `In relative time` = '後' (suffix after duration: `2時間前`, `3日後`).
- **Voice and register**: Polite product Japanese (です/ます) for descriptions; buttons use nominal forms (作成, 更新, 削除, キャンセル) or `〜を作成` patterns. Avoid over-formal filler.
- No em dashes.

**Japanese anti-calque reference** (enforced by `i18n:audit:ja`):

| English               | Never use                                  | Use instead                       |
| --------------------- | ------------------------------------------ | --------------------------------- |
| Social providers      | ソーシャルログイン, ソーシャルプロバイダー | OAuth プロバイダー                |
| Logs                  | 日誌                                       | ログ                              |
| Token                 | 証票, 代金トークン                         | トークン                          |
| Bucket                | 桶, バケツ                                 | バケット                          |
| tenant (user-facing)  | テナント                                   | 顧客, 組織, Multi-tenancy (label) |
| Credentials (DB, API) | ログイン情報                               | アクセス資格情報                  |
| Scale (plan name)     | スケールプラン                             | Scale (Latin)                     |

### Language: Brazilian Portuguese (`pt-br`)

- **Files**: structured catalog `src/lib/i18n/messages/pt-br.ts`; dictionaries `src/lib/i18n/dictionaries/pt-br/*.ts` (merged in `dictionaries/pt-br/index.ts`). <!-- pragma: allowlist secret -->
- **Audit**: `bun run i18n:audit:pt-br` (`scripts/i18n-audit-pt-br.ts`). It also fails on any `t('...')` literal without an entry, on lost placeholders, and on English number formats.
- **Code**: the ID is lowercase `pt-br`, because the server matches `X-Appwrite-Locale` against its own lowercase codes. `Intl` and date libraries get `pt-BR` through `getIntlLocale()`.
- **Amounts built in code**: a formatted number, size, or price goes through `localizeDigits()` or `formatDollars()` in `src/lib/i18n/currency.ts`. On public pages, which render on the server, use `<Digits>` and `<Dollars>` from `components/global/shared/Dollars.tsx`. Dates use `formatLocalizedDate()`, which also puts the day first and uses the 24-hour clock.
- **Direction**: LTR.
- **Variant**: Brazil only. Never European Portuguese (ficheiro, utilizador, palavra-passe, ecrã, telemóvel, partilhar, guardar, eliminar, aceder, gerir, definições, ligação, registo, equipa, base de dados).
- **Keep in English (Latin script)**:
  - **Brand name**: `Appwrite`, and every `Appwrite …` compound in full (`Appwrite Cloud`, `Appwrite Network`, `Appwrite Sites`).
  - **Sub-brand and feature proper nouns**: TablesDB, DocumentsDB, VectorsDB, Magic URL, Email OTP, Command Center, AI Arena, Agent Skills, Advisor, Explorer, Distribution, Firewall, Presences, Realtime, Rollouts, Rewind, Zero, Beep, Init, Threads, Arena, and plan names (Free, Start, Pro, Scale, Enterprise): 'plano Pro', never 'plano Profissional'.
  - **Technical terms** Brazilian developers say in English: API, SDK, CLI, OAuth, MFA, TOTP, JWT, SSO, SSR, CSR, CDN, DNS, TLS, WAF, DDoS, REST, GraphQL, webhook, endpoint, serverless, backend, frontend, cron, Git, branch, commit, merge, pull request, build, deploy, rollback, runtime, framework, bucket, token, log, cache, cluster, pooler, schema, trigger, view, backup, failover, uptime, cold start, prompt, sandbox, hash, payload, cookie, bot, open source, self-hosted.
- **Standalone product names (translate in menus and titles)**: Auth = 'Autenticação', Databases = 'Bancos de dados', Storage = 'Armazenamento', Functions = 'Funções', Messaging = 'Mensagens', Sites = 'Sites', Videos = 'Vídeos', Monitors = 'Monitores', Reviews = 'Revisões', Domains = 'Domínios', Sandboxes = 'Sandboxes', Analytics = 'Analytics', Realtime = 'Realtime', Firewall = 'Firewall', Agent = 'Agente', Environments = 'Ambientes'.
- **Glossary (do not deviate)**:
  - **Actions**: Create = 'Criar', Add = 'Adicionar', Update = 'Atualizar', Save = 'Salvar', Delete = 'Excluir' (never 'Deletar'), Remove = 'Remover', Cancel = 'Cancelar', Enable = 'Ativar' and Disable = 'Desativar' (never 'Habilitar'), Copy = 'Copiar', Search = 'Buscar', Upload = 'Enviar' (noun: 'upload'), Download = 'Baixar' (noun: 'download'), Run/Execute = 'Executar', Deploy = 'Fazer deploy', Redeploy = 'Refazer deploy', Upgrade (plan) = 'Fazer upgrade', Downgrade = 'Fazer downgrade', Sign in = 'Entrar', Sign up = 'Criar conta', Sign out = 'Sair', Learn more = 'Saiba mais', Get started = 'Começar', Retry/Try again = 'Tentar novamente', Contact sales = 'Falar com vendas', Contact support = 'Falar com o suporte', Open in new tab = 'Abrir em nova aba', Go back = 'Voltar', Docs = 'Docs' in menus and buttons ('Ver docs') and 'documentação' in sentences.
  - **Platform**: Organization = 'organização', Project = 'projeto', Team = 'equipe' (never 'time'), Member = 'membro', Membership = 'associação', Role = 'papel' (never 'função', which is Functions), User = 'usuário', Account = 'conta', Settings = 'Configurações', Overview = 'Visão geral', Dashboard = 'painel', Usage = 'uso', Activity = 'Atividade', Environment = 'ambiente', Environment variable = 'variável de ambiente', Secret = 'segredo' ('client secret' in OAuth settings), API key = 'chave de API', Permission = 'permissão', Scope = 'escopo', Session = 'sessão', Password = 'senha', Email = 'e-mail', Phone = 'telefone', Domain = 'domínio', Certificate = 'certificado', Repository = 'repositório', Region = 'região', Production = 'produção', Provider = 'provedor', Feature = 'recurso', Request = 'requisição' (HTTP) or 'solicitação' (asking for something), Response = 'resposta', Rate limit = 'limite de requisições', Timeout = 'tempo limite', Bandwidth = 'largura de banda', Execution = 'execução', Schedule = 'agendamento', Alert = 'alerta', Downtime = 'indisponibilidade', Agent = 'agente', AI = 'IA', Coding agent = 'agente de programação', Hostname = 'hostname', Preset = 'predefinição', Impersonate = 'personificar', Single sign-on = 'login único (SSO)', App = 'app', Device = 'dispositivo', Settings card = 'card'.
  - **Databases**: Database = 'banco de dados' (plural 'bancos de dados'), Table = 'tabela', Row = 'linha', Column = 'coluna', Index = 'índice', Query = 'consulta', Document = 'documento', Collection = 'coleção', Relationship = 'relacionamento', Primary key = 'chave primária', Foreign key = 'chave estrangeira', Constraint = 'restrição', Default = 'padrão', Required = 'Obrigatório', Replica = 'réplica', Extension = 'extensão', Migration = 'migração', Connection = 'conexão', Connection string = 'string de conexão', High availability = 'alta disponibilidade', Point-in-time recovery = 'recuperação pontual (PITR)', Restore = 'restaurar', Engine = 'mecanismo', Primary (node) = 'Primário'.
  - **Messaging and media**: Message = 'mensagem', Topic = 'tópico', Target = 'destino', Subscriber = 'inscrito', Push notification = 'notificação push', Rendition = 'rendition' (feminine: 'a rendition'), Playback = 'reprodução', Subtitles = 'legendas', Transcoding = 'transcodificação'.
  - **Billing**: Billing = 'Faturamento', Charge = 'cobrança', Invoice = 'fatura', Subscription = 'assinatura', Payment method = 'forma de pagamento', Add-on = 'complemento', Budget = 'orçamento', Budget cap = 'limite de orçamento', Credits = 'créditos', Trial = 'teste grátis', Seat = 'licença', Referral = 'indicação', Claim = 'resgatar' (credits) or 'reivindicar' (a Zero project), Plan = 'plano', per month = 'por mês' ('/mês' after a price).
- **Gender of borrowed words**: masculine for deploy, build, bucket, token, log, webhook, endpoint, schema, cluster, backup, commit, merge, pull request, runtime, framework, cache, SDK, trigger, sandbox, uptime, app, console ('o Console'); feminine for branch, API, URL, CLI, CDN, view, tag, thread, skill, stack.
- **Statuses**: Ativo, Inativo, Pronto, Em build (Building), Processando, Pendente, Aguardando, Na fila, Agendado, Enviado, Entregue, Concluído, Falhou, Cancelado, Pausado, Expirado, Verificado, Bloqueado, Desativado. Match the noun when the key names one ('Sessão expirada').
- **Filter operators**: 'é igual a', 'é diferente de', 'contém', 'não contém', 'começa com', 'termina com', 'está vazio', 'não está vazio', 'maior que', 'menor que', 'entre'.
- **Voice and register**: 'você', direct and professional, and only where the sentence needs it. Buttons, menu items and dialog titles use the infinitive ('Criar projeto', 'Excluir bucket'); instructions and descriptions use the imperative ('Crie um projeto para começar.'); progress uses the gerund ('Salvando...'). Sentence case always, also where English uses title case.
- **Feedback copy**: success is noun plus participle ('Bucket criado'), without 'com sucesso'. 'Failed to…', 'Could not…' and 'Unable to…' are 'Não foi possível…'. Something went wrong = 'Algo deu errado'. No 'por favor' for "please".
- **Numbers and prices in fixed copy**: '1,000' is '1.000', '1.5 GB' is '1,5 GB', '99.99%' is '99,99%', '$25' is 'US$ 25', '$0.10' is 'US$ 0,10', '/mo' is '/mês'. '3:00 PM' is '15h'. Versions, IP addresses, model names, and code keep their dots.
- **Gender**: prefer wording that does not mark the reader's gender ('Boas-vindas', not 'Bem-vindo'; 'quem administra', 'pessoas da equipe' where it reads naturally).
- **Relative time**: `Ago relative time` = 'há' and `In relative time` = 'em', both before the duration ('há 2 horas', 'em 3 dias').
- No em dashes.

**Brazilian Portuguese anti-calque reference** (the first table is enforced by `i18n:audit:pt-br`):

| English                  | Never use                     | Use instead                        |
| ------------------------ | ----------------------------- | ---------------------------------- |
| Delete                   | deletar, eliminar             | excluir                            |
| Enable / Disable         | habilitar / desabilitar       | ativar / desativar                 |
| Deployment               | implantação, implementação    | deploy                             |
| Bucket                   | balde                         | bucket                             |
| Database                 | base de dados                 | banco de dados                     |
| Open source              | código aberto                 | open source                        |
| Customize                | customizar                    | personalizar                       |
| Successfully             | com sucesso                   | (drop)                             |
| Please (UI copy)         | por favor                     | (drop; start with the verb)        |
| Tenant                   | inquilino, locatário          | cliente, organização               |
| Social login / providers | login social, provedor social | OAuth, provedores OAuth            |

| English concept             | Awkward calque                          | Natural Portuguese                                                     |
| --------------------------- | --------------------------------------- | ---------------------------------------------------------------------- |
| supports X                  | suporta X                               | oferece suporte a X, aceita X, funciona com X                          |
| build an app                | construir um app                        | criar, desenvolver um app                                              |
| ship                        | enviar, embarcar                        | lançar, colocar no ar, entregar                                        |
| out of the box              | fora da caixa                           | já incluso, pronto para usar                                           |
| under the hood              | sob o capô                              | por baixo dos panos, internamente                                      |
| Credentials (DB, API, S3)   | dados de login                          | credenciais de acesso                                                  |
| address an issue            | endereçar um problema                   | resolver, tratar um problema                                           |
| eventually                  | eventualmente                           | com o tempo, por fim                                                   |
| assume                      | assumir                                 | presumir                                                               |
| this will allow you to      | isso irá permitir que você              | com isso, você pode; permite                                           |
| your data, your users       | seus dados, seus usuários in every line | drop the possessive when the owner is obvious ('os dados do projeto') |

### Adding a new language

1. **Catalog**: create `src/lib/i18n/messages/<lang>.ts` exporting a catalog typed as `EnCatalog`, spreading `enCatalog` and overriding translated sections. <!-- pragma: allowlist secret -->
2. **Dictionaries**: create `src/lib/i18n/dictionaries/<lang>/` mirroring the `he/` per-domain files (databases, sites, functions, auth-storage, project-misc, organizations, account-global, shared-ui, marketing, product-pages, etc.) plus an `index.ts` that merges them.
3. **Wiring**: add the language to `SupportedLanguage` and the resolver in `src/lib/i18n/active-language.ts` (include browser-locale auto-detection), register the catalog in `src/lib/i18n/index.tsx`, add the dictionary to `LANGUAGE_DICTIONARIES` in `src/lib/i18n/translate.ts`, and add the option to the debug menu language submenu in `DebugMenu.tsx` using **English-only** labels (set `pageDirection: 'rtl'` on selection if the language is RTL). Do not translate the debug menu itself.
4. **SDK locale**: no change needed - `setLocale` uses the resolved language automatically.
5. **Language block in this file**: add a **Language: X** section with glossary, voice/register, direction, Latin-script terms, and language-specific anti-calque examples (see Hebrew as the template).
6. **Audit script**: add `scripts/i18n-audit-<lang>.ts` and `i18n:audit:<lang>` in `package.json` with regex rules for that language's forbidden terms and calques.
7. **Translate and verify**: translate against the glossary, run the quality workflow, coverage check, and `bun run i18n:audit:<lang>` before merging.

---

## Blog and changelog content (SEO / Google Discover)

Blog posts and changelog entries are optimized for Google Search and Google Discover. Keep these invariants when adding or editing content.

### Cover images (CRITICAL - Discover requires large images)

- **Minimum width: 1200px** (`MIN_COVER_IMAGE_WIDTH` in `src/lib/seo/cover-constants.ts`). Google Discover only features content with large images (at least 1200px wide) combined with the `max-image-preview:large` robots directive (set site-wide in `src/lib/seo/indexing.ts`).
- **Recommended size**: 1920x1080 (the `blog` preset in the cover generator) or any 16:9 image at 1200px+ wide.
- **New blog post covers**: place them at `public/images/blog/<slug>/cover.avif` and set `cover:` in the post frontmatter. `scripts/generate-blog-images.ts` automatically upscales sources below 1200px and warns; prefer sources that are already large enough.
- **After adding or changing any cover**: run `bun run generate:cover-manifest`. This regenerates `src/lib/seo/cover-dimensions.json`, which the SEO helpers use to emit accurate `og:image:width` / `og:image:height`. The script warns about undersized covers; fix them with `bun run generate:content-covers` (upscales in place, aspect ratio preserved). The manifest is also regenerated during `bun run build`.
- **Never** claim 1200x630 for a cover that has different dimensions; the manifest lookup handles this - do not hardcode dimensions in meta tags.
- **Never add a per-post cover generator function.** A cover is a finished image that ships in `public/images/`, not code. Do not add a `generate<Post>Cover` function or an `IMAGE_GENERATORS` entry to `scripts/generate-blog-images.ts` for a new post, and never run that script for a slug whose cover already exists: the generator re-renders `cover.avif` and silently overwrites the shipped one. To convert an inline screenshot for a post without a generator, convert it outside the cover path and commit only the `.avif`.

### Article meta and structured data

- Blog post meta tags come from `getBlogPostMetaTags` in `src/lib/blog/seo.ts`: `og:type=article`, `article:published_time` / `article:modified_time` / `article:section` / `article:author`, real cover dimensions, canonical, and Twitter card. Pass resolved authors from the route.
- Blog post JSON-LD comes from `getBlogPostSchema` (BlogPosting with `mainEntityOfPage`, author `image` + `sameAs` from the author frontmatter, and publisher logo). Keep author frontmatter (`avatar`, `twitter`, `linkedin`, `github`) filled in for E-E-A-T signals.
- Changelog entries use `getChangelogEntryMetaTags` and `getChangelogEntrySchema` from `src/lib/changelog/seo.ts`; the entry `cover` frontmatter is used as `og:image` (with real dimensions), falling back to the dynamic OG card.
- Post/entry `date` (and `lastUpdated` for blog) frontmatter must be accurate; they feed `article:*` meta, JSON-LD dates, sitemap `lastmod`, and RSS `pubDate`.

### Feeds

- RSS feeds are served at `/blog/rss.xml` and `/changelog/rss.xml` (`src/routes/_api/*/rss[.]xml.tsx`, built with `buildRssFeed` from `src/lib/seo/rss.ts`). Blog and changelog pages expose them via `<link rel="alternate" type="application/rss+xml">`. No manual updates needed; feeds are generated from content at request time.

### Removing a blog post

Do not delete a post's `.markdoc` file or images. Add `removed: true` to its frontmatter instead. A removed post:

- Is left out of the generated manifest (`src/lib/blog/generated/manifest.ts`) and the lazy body glob (`generated/post-loaders.ts`), so it never renders and its body is not bundled. It does not appear on the blog index, categories, author pages, search, related posts, RSS, sitemaps, or llms exports. An author whose posts are all removed has no author page (404, not prerendered or in the sitemap).
- Redirects (301) to `/home`, including its `.md` export (`getRemovedBlogPostRedirectTarget`, slugs in `generated/removed.ts`).
- Has its images pruned from `dist/client` after `vite build` (`bun run prune:removed-blog-assets`), except images that live content still references (e.g. a changelog cover).

After flagging a post:

1. Run `bun run generate:blog-manifest` and `bun run generate:cover-manifest`, and commit the regenerated files.
2. Run `bun run lint:removed-blog-links` (also in CI) and remove every link it reports: drop "related reading" list items and `arrow_link` blocks, unwrap or rewrite inline links so the sentence still reads well. Point legacy redirects that targeted the post at `/home`.

### Runtime version tables

The version tables on the runtimes page and the runtime lifecycle page are generated, and have no fixed column widths so they fit the docs column. Never edit the `src/content/docs-partials/runtimes-*.md` partials by hand.

- **Source of truth:** `src/lib/docs/runtimes.json`. It holds each version's architectures, upstream end-of-life date and `deprecated` flag (copied from the runtime catalog), and the lists of runtimes enabled on Appwrite Cloud.
- **When it changes:**
  - a release of `appwrite/runtimes` adds or removes a version;
  - Cloud enables or disables a runtime;
  - an upstream end-of-life date is set.
- **End-of-life dates:** for runtimes whose `policy` is `fixed`, they come from open-runtimes, whose runtime lifecycle workflow keeps an `eol` on every build version in `ci/runtimes.toml` in line with upstream. Run `bun run sync:runtime-eol` to copy them in (`--check` exits 1 when they differ), then regenerate. Never type a date by hand for a version open-runtimes builds; versions it no longer builds keep the date they have.
- **`asOf`:** the date the per-runtime summary ("next end of life") is computed from. Move it to today whenever you edit the file.
- **Sites frameworks:** the framework table reads each framework's default `buildRuntime` from `app/config/frameworks.json` at the repository root (`APPWRITE_REPO` overrides the path), so regenerate after changing a default.
- **Sites runtimes page:** `src/content/docs/products/sites/runtimes` has one section per runtime with a version in the Cloud Sites list, each including `runtimes-sites-<id>.md`. When Cloud enables Sites on another runtime, add its section there.
- **After editing it:** run `bun run generate:runtime-docs` (`generate:docs` runs it too) and commit the regenerated partials.
- **Stage file:** the generator also writes the dates the docs publish to `app/config/runtime-stages.json` at the repository root, which the server enforces when `_APP_COMPUTE_RUNTIME_STAGES` is `enabled`, and to `public/runtime-stages.json` (served at `/runtime-stages.json`). A stage given as a month takes effect on the month's last day, and `replacement` is a newer version of the runtime that is enabled on Cloud and supported for longer: the newest LTS among them, or the newest when none is an LTS. A version is never replaced by an older one, or by one that reaches its end of life first; with none enabled, it has no replacement yet. Commit both with the partials. A date change reaches Cloud with the next server release.
- **How stages are dated:**
  - Dates come only for runtimes whose `policy` is `fixed` and whose version has an end of life.
  - Stages count from the end of life, or from `schedule.announced` (the day the schedule was published) when that is later. Builds are blocked `frozenAfterMonths` after it, and the version is migrated `migratedAfterMonths` after it.
  - Versions counted from the announcement month form the first cohort (`runtimes-cohort.md`), one row per runtime. Never move `announced` later once published: it would push the first cohort's dates back.
  - Every other version shows a dash.

### Static OG images

- Do not reference static files under `/images/open-graph/` (removed). Default OG images use the dynamic `/og/image.png` endpoint via `buildOgImageUrl` - see `getMarketingHomeOgImage` in `src/lib/marketing/route-meta.ts` for the pattern.

---

## WebMCP tools

appwrite.io exposes tools to in-browser agents through [WebMCP](https://webmachinelearning.github.io/webmcp/) (`document.modelContext`).

- A tool set is a folder under `src/lib/webmcp/` (today `site/`, for the public site):
  - `tools.ts`: `installSiteTools()` registers every tool with a literal `modelContext.registerTool({...})` and forwards each call to handlers connected later. It runs as an inline script (`SITE_TOOLS_SCRIPT`, rendered with `ScriptOnce` by the `_marketing` and `/docs` layouts), so the tools register while the HTML parses. It is serialized with `toString()`, so it must stay self-contained: no imports or outside values at runtime.
  - `actions.ts`: what each tool does, as `siteHandlers()` keyed by tool name.
  - `use-site-tools.ts`: the hook those layouts call. It installs the tools after a client-side navigation, loads `actions.ts` (only in browsers that have WebMCP), connects the handlers, and unregisters the tools when the layout unmounts.
- Why inline: agent-readiness scanners (Ora) read only inline scripts and same-origin `<script src>`. They don't follow TanStack's modulepreloaded chunks or `import()`, and appwrite.io's chunks are on a CDN origin. Keep the definitions literal; don't build them from arrays or helpers.
- `src/lib/webmcp/calls.ts`: the `ToolError` result and `recordCalls()`, which sends a `WebMCP Tool Called` analytics event (tool and status, never input) for every call.
- Name tools `verb_noun` in snake_case, give each a `title`, describe what it returns in one sentence, and describe every input property.
- Annotations must match behaviour: `readOnlyHint` for tools that only read, `untrustedContentHint` when output contains text other people wrote, and `consequentialHint` for tools that buy, send, delete or publish. Omit a hint instead of setting it to `false`.
- On failure, an action resolves `toolError(code, message, retryable)` instead of throwing. A tool that navigates answers before navigating: leaving the layout unregisters it, and a tool unregistered mid-call never delivers its result.
- Cover tool changes in `e2e/website.webmcp.spec.ts` through `openAsAgent()`. Run it against Chrome's native API with `E2E_WEBMCP_CHANNEL=chrome` (Chrome 149+); CI's bundled Chromium uses a registry that follows the spec.

## Environment

For screenshot captures, set `VITE_CONSOLE_SCREENSHOT_MODE=true` before starting the dev or production server. Screenshot mode defaults to off when unset. A saved browser preference overrides the environment default; typing `smile` outside an input or editor toggles the mode and saves that choice. Remove `screenshot:modeOpen` from localStorage to use the environment default again.

Set `VITE_APPWRITE_ENDPOINT` in `.env` (default: `https://cloud.appwrite.io/v1`). Project endpoints are dynamic (per-project region); use `getApiEndpoint(region)` and `getProjectApiEndpoint(projectId)` from `@/lib/appwrite/sdk` for URL construction.

---

## Cursor Cloud specific instructions

- **Runtime/package manager**: This project uses **Bun** (not npm/pnpm). `bun.lock` is the only lockfile, and `lint:sdk-pins` scans every lockfile it finds. Use `bun run <script>` for all scripts in `package.json`. Bun is installed at `~/.bun/bin/bun`; the update script runs `bun install`.
- **Backend**: The console talks to the API at `VITE_APPWRITE_ENDPOINT` (see `## Environment` above). Copy `.env` from `.env.example` (`.env` is gitignored). To run against this repository's server, start the stack from the repository root (`docker compose up -d`, see the root `AGENTS.md`) and set `VITE_APPWRITE_ENDPOINT=http://localhost/v1` and `VITE_CONSOLE_PROFILE=self-hosted`. In Cloud Agent VMs, the endpoint, the console fingerprint key, and other `VITE_*` values are injected as secrets and take precedence over the placeholder values in `.env.example`.
- **Standard commands** (see README "Scripts" and `package.json`): `bun run dev` (Vite dev server on port 3000), `bun run lint` (ESLint), `bun run check` (`tsc --noEmit`), `bun run test` / `bun run e2e` (Playwright; needs `bun run install-browsers` first plus a reachable backend and `E2E_TEST_EMAIL`/`E2E_TEST_PASSWORD` or `E2E_TEST_SESSION_SECRET`). Database write suites need `E2E_ORG_ID` (Frankfurt). Use `bun run e2e:mysql`, `bun run e2e:postgres`, `bun run e2e:tablesdb`, `bun run e2e:documentsdb`, `bun run e2e:vectorsdb`, or `bun run e2e:databases` to run only those projects.
- **Type checking**: Run `bun run lint:types` before pushing. CI requires a clean `bun run check`. Fix type errors at their source. Both lint and CI reject `types-baseline.json`.
- **Login for manual testing**: Log into the dev server (`http://localhost:3000/sign-in`) with the injected `E2E_TEST_EMAIL` / `E2E_TEST_PASSWORD` secrets. Pre-launch is off by default; if it was enabled via env, unset or set `VITE_CONSOLE_PRE_LAUNCH=false` before testing the full site. The account's project creation may be blocked by org permissions/plan limits on some orgs; project-scoped write actions (e.g. creating an Auth user, storage bucket, or database inside an existing project) work for hello-world verification.
- **Vite alias**: `vite` is aliased to `npm:rolldown-vite` (Rolldown), so dev/build logs mention `ROLLDOWN-VITE`; this is expected.

### Console database e2e

Write coverage for MySQL, Postgres, TablesDB, DocumentsDB, and VectorsDB lives under `e2e/console.{mysql,postgres,tablesdb,documentsdb,vectorsdb}.spec.ts` with shared helpers in `e2e/helpers/` and worker fixtures in `e2e/fixtures/`. Follow these rules for any new database e2e:

- **One project + one database per suite.** Use a worker-scoped fixture (`mysqlSuite`, `postgresSuite`, `tablesdbSuite`, `documentsdbSuite`, `vectorsdbSuite`) so every test in that Playwright project reuses the same project and database. Do not create a new project or database per test. Dedicated compute keys take minutes to provision; deleting a project forces the next test to wait for a new key.
- **New tables, not new databases, for extra coverage.** Extra column types, index algorithms, relationships, and enums belong in additional tables (or collections) inside the shared database.
- **Always delete the project in fixture teardown.** Operate only in `E2E_ORG_ID`. Register the project id as soon as create returns, then delete via the Console API in `finally` (UI danger-zone is only a fallback). Playwright `globalTeardown` also deletes registered leftovers and stale `e2e-*` projects so a failed or timed-out suite cannot accumulate dedicated databases. Use `bun run e2e:cleanup-projects -- --all` to purge every leftover disposable project in the org.
- **Keep `workers: 1`** on each write Playwright project so the worker fixture is shared. Serial `test.describe` is required when later tests depend on tables or schema created earlier in the same file.
- **Skip without `E2E_ORG_ID`.** Enable database feature flags before navigating (`enableDatabaseFeatureFlags`). Prefer Frankfurt (`fra`) when creating projects.
