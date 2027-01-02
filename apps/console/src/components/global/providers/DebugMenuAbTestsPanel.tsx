import { useAuth } from '@/components/global/auth/RequireAuth'
import { Badge } from '@/components/ui/badge'
import { Label } from '@/components/ui/label'
import { getIntlLocale } from '@/lib/i18n/date-format'
import {
  AB_TESTS,
  getAbTestStatus,
  getAbTestVariant,
  getAssignedVariant,
  readAbTestCookie,
  setAbTestOverride,
  useAbTestOverride,
  type AbTest,
  type AbTestStatus,
} from '@/lib/ab-tests'

const MUTED = 'text-[11px] leading-relaxed text-[var(--network-globe-edge)]/80'
const ASSIGNED = ''

const STATUS_BADGES: Record<
  AbTestStatus,
  { label: string; variant: 'success' | 'processing' | 'info' }
> = {
  running: { label: 'Running', variant: 'success' },
  scheduled: { label: 'Scheduled', variant: 'processing' },
  ended: { label: 'Ended', variant: 'info' },
}

function formatDay(value: string | undefined) {
  if (!value) return null
  return new Date(value).toLocaleDateString(getIntlLocale(), {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    timeZone: 'UTC',
  })
}

function formatWindow(test: AbTest) {
  const start = formatDay(test.startsAt)
  const end = formatDay(test.endsAt)
  if (start && end) return `${start} → ${end} (UTC)`
  if (start) return `From ${start} (UTC)`
  if (end) return `Until ${end} (UTC)`
  return 'No end date'
}

/** Debug → A/B tests: every test, its window, and the variant you get. */
export function DebugMenuAbTestsPanel() {
  return (
    <div className="space-y-4 px-1 py-1" aria-label="A/B tests">
      {AB_TESTS.length === 0 ? (
        <p className={`px-3 py-2.5 ${MUTED}`}>No A/B tests.</p>
      ) : (
        AB_TESTS.map((test) => <AbTestRow key={test.id} test={test} />)
      )}
      <p className={`px-3 pb-2 ${MUTED}`}>
        A picked variant applies in this browser only, also outside the
        test&apos;s window, and is never reported as an exposure.
      </p>
    </div>
  )
}

function AbTestRow({ test }: { test: AbTest }) {
  const { account } = useAuth()
  const accountId = (account as { $id?: string } | null | undefined)?.$id
  const override = useAbTestOverride(test.id)
  const status = getAbTestStatus(test)
  const badge = STATUS_BADGES[status]
  // Visitor tests keep the guest's variant in a cookie, not in a hash.
  const assigned =
    test.unit === 'visitor'
      ? readAbTestCookie(test, document.cookie)
      : accountId
        ? getAssignedVariant(test, accountId)
        : null
  const current =
    test.unit === 'visitor'
      ? (override ?? assigned ?? test.variants[0].id)
      : getAbTestVariant(test, accountId, override)
  const currentVariant =
    test.variants.find((variant) => variant.id === current) ?? test.variants[0]
  const selectId = `ab-test-${test.id}`

  return (
    <section
      className="space-y-2 rounded-lg px-3 py-2.5"
      data-ab-test={test.id}
    >
      <div className="flex items-center justify-between gap-2">
        <Label
          htmlFor={selectId}
          className="text-[13px] font-medium text-foreground"
        >
          {test.name}
        </Label>
        <Badge variant={badge.variant} className="shrink-0 text-[10px]">
          {badge.label}
        </Badge>
      </div>
      <p className={MUTED}>{test.description}</p>
      <p className={MUTED}>
        <code className="text-foreground/80">{test.id}</code> ·{' '}
        {formatWindow(test)}
        {test.report ? (
          <>
            {' '}
            · report <code className="text-foreground/80">{test.report}</code>
          </>
        ) : null}
      </p>
      {/*
        Native select: its list opens inside the debug menu, so picking an
        option never reads as a click outside that closes the menu.
      */}
      <select
        id={selectId}
        value={override ?? ASSIGNED}
        onChange={(event) =>
          setAbTestOverride(test.id, event.target.value || null)
        }
        className="h-8 w-full cursor-pointer rounded-md border border-border bg-background px-2.5 text-[12px] text-foreground"
      >
        <option value={ASSIGNED}>
          {assigned ? `Assigned (${assigned})` : 'Assigned'}
        </option>
        {test.variants.map((variant, index) => (
          <option key={variant.id} value={variant.id}>
            {index === 0 ? `${variant.id} (control)` : variant.id}
          </option>
        ))}
      </select>
      <p className={MUTED}>
        You get <span className="text-foreground">{current}</span>
        {override
          ? ', picked in this browser'
          : status === 'running'
            ? ', assigned to your account'
            : `, the control outside the window${assigned ? ` (assigned ${assigned} while it runs)` : ''}`}
        . {currentVariant.description}
      </p>
    </section>
  )
}
