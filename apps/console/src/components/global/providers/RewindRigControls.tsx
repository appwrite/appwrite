import { useEffect, useState, type ReactNode } from 'react'
import { ChevronDown } from 'lucide-react'
import { DebugMenuSwitch } from '@/components/global/providers/DebugMenuSwitch'
import { Input } from '@/components/ui/input'
import { Slider } from '@/components/ui/slider'
import {
  agentDate,
  joinedDate,
  maxAgentDay,
  maxJoinedDay,
  projectDate,
  REWIND_RIG_PRESETS,
  RIG_COUNTRIES,
  rigToday,
  setRewindRig,
  setRewindRigValues,
  useRewindRig,
  type RewindRigStep,
  type RewindRigValues,
} from '@/lib/rewind/rig'
import { dayOfYear } from '@/lib/rewind/dates'
import { getRegion, REGION_IDS } from '@/lib/rewind/places'
import { PRODUCT_IDS, PRODUCT_LABELS } from '@/lib/rewind/products'
import { countryName } from '@/lib/rewind/story'
import type { RewindSlideId } from '@/lib/rewind/types'
import { cn } from '@/lib/utils'

type SectionId =
  | 'person'
  | 'steps'
  | 'products'
  | 'agent'
  | 'traffic'
  | 'ships'
  | 'world'
  | 'users'
  | 'card'

const SECTION_OF: Record<RewindSlideId, SectionId> = {
  opening: 'person',
  arrival: 'person',
  tenure: 'person',
  steps: 'steps',
  products: 'products',
  agents: 'agent',
  days: 'traffic',
  ships: 'ships',
  world: 'world',
  next: 'users',
  quest: 'traffic',
  blueprint: 'traffic',
  start: 'traffic',
  card: 'card',
}

const STEPS: [RewindRigStep, string][] = [
  ['web', 'Web app'],
  ['mobile', 'Mobile app'],
  ['table', 'Table'],
  ['key', 'API key'],
  ['user', 'First user'],
  ['deploy', 'Deployment'],
]

const COUNTRIES = [...RIG_COUNTRIES, '']
const REGIONS = [...REGION_IDS, '']

// Traffic runs from nothing to a million requests a day, users to 200,000.
const toCount = (position: number, most: number) =>
  position === 0 ? 0 : Math.round(most ** (position / 100))
const fromCount = (count: number, most: number) =>
  count === 0 ? 0 : Math.max(1, (Math.log(count) / Math.log(most)) * 100)
const MOST_REQUESTS = 1_000_000
const MOST_USERS = 5000

// Steps run from a minute to two months, so the slider is logarithmic.
const LONGEST_STEP = 60 * 24 * 60
const toStep = (position: number) =>
  Math.max(1, Math.round(LONGEST_STEP ** (position / 100)))
const fromStep = (minutes: number) =>
  Math.round((Math.log(minutes) / Math.log(LONGEST_STEP)) * 100)
const stepText = (minutes: number) =>
  minutes < 120
    ? `${minutes} min`
    : minutes < 2880
      ? `${Math.round(minutes / 60)} hr`
      : `${Math.round(minutes / 1440)} days`

const formatDate = (date: Date) =>
  date.toLocaleDateString('en', {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  })

function Row({
  label,
  value,
  children,
}: {
  label: string
  value?: ReactNode
  children?: ReactNode
}) {
  return (
    <div>
      <div className="flex min-h-5 items-center justify-between gap-3 text-[12px]">
        <span className="text-foreground">{label}</span>
        <span className="text-end tabular-nums text-muted-foreground">
          {value}
        </span>
      </div>
      {children ? <div className="mt-2">{children}</div> : null}
    </div>
  )
}

function Range({
  label,
  text,
  value,
  min = 0,
  max,
  disabled,
  onChange,
}: {
  label: string
  text: string
  value: number
  min?: number
  max: number
  disabled?: boolean
  onChange: (value: number) => void
}) {
  return (
    <Row label={label} value={text}>
      <Slider
        dir="ltr"
        aria-label={label}
        value={[value]}
        min={min}
        max={max}
        disabled={disabled}
        onValueChange={([next]) => onChange(next)}
      />
    </Row>
  )
}

function Toggle({
  label,
  checked,
  onChange,
}: {
  label: string
  checked: boolean
  onChange: (checked: boolean) => void
}) {
  return (
    <Row
      label={label}
      value={
        <DebugMenuSwitch
          aria-label={label}
          checked={checked}
          onCheckedChange={onChange}
        />
      }
    />
  )
}

function Section({
  title,
  isOpen,
  isCurrent,
  onToggle,
  children,
}: {
  title: string
  isOpen: boolean
  isCurrent: boolean
  onToggle: () => void
  children: ReactNode
}) {
  return (
    <div className="border-t border-border">
      <button
        type="button"
        aria-expanded={isOpen}
        onClick={onToggle}
        className="flex w-full cursor-pointer items-center gap-2 px-3 py-2.5 text-start text-[13px] font-medium text-foreground"
      >
        <span className="flex-1">{title}</span>
        {isCurrent ? (
          <span className="text-[11px] font-normal text-[#fd366e]">
            This slide
          </span>
        ) : null}
        <ChevronDown
          className={cn(
            'size-3.5 text-muted-foreground transition-transform',
            isOpen && 'rotate-180',
          )}
          aria-hidden
        />
      </button>
      {isOpen ? <div className="space-y-3.5 px-3 pb-4">{children}</div> : null}
    </div>
  )
}

/**
 * Everything Rewind reads, as sliders. One switch goes back to the real
 * account. With `slide`, the controls for that slide open by themselves.
 */
export function RewindRigControls({ slide }: { slide?: RewindSlideId }) {
  const { enabled, autoplay, preset, values } = useRewindRig()
  const current = slide ? SECTION_OF[slide] : null
  const [open, setOpen] = useState<SectionId | null>(current ?? 'person')
  useEffect(() => {
    if (current) setOpen(current)
  }, [current])

  const set = (update: Partial<RewindRigValues>) => setRewindRigValues(update)
  const today = rigToday()
  const section = (id: SectionId, title: string, children: ReactNode) => (
    <Section
      title={title}
      isOpen={open === id}
      isCurrent={current === id}
      onToggle={() => setOpen(open === id ? null : id)}
    >
      {children}
    </Section>
  )

  return (
    <div dir="ltr" className="text-start">
      <div className="space-y-3 px-3 py-3">
        <Toggle
          label="Use my account"
          checked={!enabled}
          onChange={(checked) => setRewindRig({ enabled: !checked })}
        />
        <Toggle
          label="Autoplay with test data"
          checked={autoplay}
          onChange={(checked) => setRewindRig({ autoplay: checked })}
        />
      </div>

      <div className="flex flex-wrap gap-1.5 px-3 pb-3">
        {REWIND_RIG_PRESETS.map((entry) => (
          <button
            key={entry.id}
            type="button"
            title={entry.description}
            aria-pressed={enabled && preset === entry.id}
            onClick={() =>
              setRewindRig({
                enabled: true,
                preset: entry.id,
                values: entry.values,
              })
            }
            className={cn(
              'cursor-pointer rounded-md border px-2 py-1 text-[12px] transition-colors',
              enabled && preset === entry.id
                ? 'border-[#fd366e] text-foreground'
                : 'border-border text-muted-foreground hover:text-foreground',
            )}
          >
            {entry.label}
          </button>
        ))}
      </div>

      <div className={cn('transition-opacity', !enabled && 'opacity-60')}>
        {section(
          'person',
          'Person and join date',
          <>
            <Row label="Name">
              <Input
                aria-label="Name"
                value={values.name}
                className="h-8 text-[13px]"
                onChange={(event) => set({ name: event.target.value })}
              />
            </Row>
            <Range
              label="Joined"
              text={formatDate(joinedDate(values.joinedDay))}
              value={values.joinedDay}
              max={maxJoinedDay()}
              onChange={(joinedDay) => set({ joinedDay })}
            />
            <Range
              label="Days in the Console"
              text={String(values.consoleDays)}
              value={values.consoleDays}
              max={356}
              onChange={(consoleDays) => set({ consoleDays })}
            />
          </>,
        )}
        {section(
          'steps',
          'First steps',
          <>
            <Range
              label="Project created"
              text={formatDate(projectDate(values.projectDay))}
              value={values.projectDay}
              max={dayOfYear(today)}
              onChange={(projectDay) => set({ projectDay })}
            />
            {STEPS.map(([id, label]) => {
              const minutes = values.steps[id]
              const update = (next: number | null) =>
                set({ steps: { ...values.steps, [id]: next } })
              return (
                <div key={id} className="flex items-end gap-3">
                  <div className="min-w-0 flex-1">
                    <Range
                      label={label}
                      text={minutes === null ? 'Never' : stepText(minutes)}
                      value={minutes === null ? 0 : fromStep(minutes)}
                      max={100}
                      disabled={minutes === null}
                      onChange={(position) => update(toStep(position))}
                    />
                  </div>
                  <DebugMenuSwitch
                    aria-label={label}
                    checked={minutes !== null}
                    onCheckedChange={(checked) => update(checked ? 30 : null)}
                  />
                </div>
              )
            })}
          </>,
        )}
        {section(
          'products',
          'Products',
          <>
            {PRODUCT_IDS.map((id) => {
              const isOn = values.products.includes(id)
              return (
                <div key={id} className="flex items-end gap-3">
                  <div className="min-w-0 flex-1">
                    <Range
                      label={PRODUCT_LABELS[id]}
                      text={
                        isOn
                          ? `Traffic weight ${values.weights[id] ?? 0}`
                          : 'Not used'
                      }
                      value={values.weights[id] ?? 0}
                      max={100}
                      disabled={!isOn}
                      onChange={(weight) =>
                        set({ weights: { ...values.weights, [id]: weight } })
                      }
                    />
                  </div>
                  <DebugMenuSwitch
                    aria-label={PRODUCT_LABELS[id]}
                    checked={isOn}
                    onCheckedChange={(checked) =>
                      set({
                        products: checked
                          ? [...values.products, id]
                          : values.products.filter((entry) => entry !== id),
                      })
                    }
                  />
                </div>
              )
            })}
            <Toggle
              label="Custom domain"
              checked={values.hasDomain}
              onChange={(hasDomain) => set({ hasDomain })}
            />
            <Toggle
              label="Git deploys"
              checked={values.hasGit}
              onChange={(hasGit) => set({ hasGit })}
            />
          </>,
        )}
        {section(
          'agent',
          'AI agent',
          <>
            <Toggle
              label="Connected an agent"
              checked={values.hasAgent}
              onChange={(hasAgent) => set({ hasAgent })}
            />
            <Range
              label="First connected"
              text={formatDate(agentDate(values.agentDay))}
              value={values.agentDay}
              max={maxAgentDay()}
              disabled={!values.hasAgent}
              onChange={(agentDay) => set({ agentDay })}
            />
            <Toggle
              label="Installed the CLI"
              checked={values.hasCli}
              onChange={(hasCli) => set({ hasCli })}
            />
          </>,
        )}
        {section(
          'traffic',
          'Project and traffic',
          <>
            <Toggle
              label="Has a project"
              checked={values.hasProject}
              onChange={(hasProject) => set({ hasProject })}
            />
            <Row label="Project name">
              <Input
                aria-label="Project name"
                value={values.projectName}
                disabled={!values.hasProject}
                className="h-8 text-[13px]"
                onChange={(event) => set({ projectName: event.target.value })}
              />
            </Row>
            <Range
              label="Requests on a normal day"
              text={values.requests.toLocaleString('en')}
              value={fromCount(values.requests, MOST_REQUESTS)}
              max={100}
              disabled={!values.hasProject}
              onChange={(position) =>
                set({ requests: toCount(position, MOST_REQUESTS) })
              }
            />
            <Range
              label="Busiest day"
              text={`${values.spike.toFixed(1)}× the average`}
              value={values.spike * 10}
              min={10}
              max={200}
              disabled={!values.hasProject || values.requests === 0}
              onChange={(spike) => set({ spike: spike / 10 })}
            />
            <Range
              label="Busiest day was"
              text={
                values.busiestDaysAgo === 0
                  ? 'Today'
                  : `${values.busiestDaysAgo} days ago`
              }
              value={values.busiestDaysAgo}
              max={values.usageDays - 1}
              disabled={!values.hasProject || values.requests === 0}
              onChange={(busiestDaysAgo) => set({ busiestDaysAgo })}
            />
            <Range
              label="Days with traffic"
              text={`${values.activeShare}%`}
              value={values.activeShare}
              max={100}
              disabled={!values.hasProject || values.requests === 0}
              onChange={(activeShare) => set({ activeShare })}
            />
            <Range
              label="Plan keeps usage for"
              text={`${values.usageDays} days`}
              value={values.usageDays}
              min={30}
              max={365}
              disabled={!values.hasProject}
              onChange={(usageDays) => set({ usageDays })}
            />
          </>,
        )}
        {section(
          'ships',
          'Deployments',
          <>
            <Range
              label="Days with a deployment"
              text={String(values.shipDays)}
              value={values.shipDays}
              max={300}
              disabled={!values.hasProject}
              onChange={(shipDays) => set({ shipDays })}
            />
            <Range
              label="Longest streak"
              text={`${values.shipStreak} days`}
              value={values.shipStreak}
              max={60}
              disabled={!values.hasProject}
              onChange={(shipStreak) => set({ shipStreak })}
            />
          </>,
        )}
        {section(
          'world',
          'Places',
          <>
            <Range
              label="Countries with traffic"
              text={String(values.countryCount)}
              value={values.countryCount}
              max={RIG_COUNTRIES.length}
              disabled={!values.hasProject}
              onChange={(countryCount) => set({ countryCount })}
            />
            <Range
              label="Home country"
              text={
                values.country ? countryName(values.country, 'en') : 'Unknown'
              }
              value={Math.max(0, COUNTRIES.indexOf(values.country))}
              max={COUNTRIES.length - 1}
              onChange={(index) => set({ country: COUNTRIES[index] })}
            />
            <Range
              label="Data center"
              text={getRegion(values.region)?.city ?? 'Self-hosted'}
              value={Math.max(0, REGIONS.indexOf(values.region))}
              max={REGIONS.length - 1}
              disabled={!values.hasProject}
              onChange={(index) => set({ region: REGIONS[index] })}
            />
            <Range
              label="Countries signed in from"
              text={String(values.sessionCount)}
              value={values.sessionCount}
              max={8}
              onChange={(sessionCount) => set({ sessionCount })}
            />
          </>,
        )}
        {section(
          'users',
          'App users',
          <Range
            label="Users"
            text={values.users.toLocaleString('en')}
            value={fromCount(values.users, MOST_USERS)}
            max={100}
            disabled={!values.hasProject}
            onChange={(position) =>
              set({ users: toCount(position, MOST_USERS) })
            }
          />,
        )}
        {section(
          'card',
          'Card and stamps',
          <>
            <Toggle
              label="Appwrite team (gold)"
              checked={values.isTeam}
              onChange={(isTeam) => set({ isTeam })}
            />
            <Toggle
              label="Paid plan (silver)"
              checked={values.isPaid}
              onChange={(isPaid) => set({ isPaid })}
            />
            <Toggle
              label="Has teammates"
              checked={values.hasTeammates}
              onChange={(hasTeammates) => set({ hasTeammates })}
            />
            <Toggle
              label="Init 5.0 ticket"
              checked={values.initTicket}
              onChange={(initTicket) => set({ initTicket })}
            />
            <Toggle
              label="Passkey"
              checked={values.passkey}
              onChange={(passkey) => set({ passkey })}
            />
            <Toggle
              label="Used a phone"
              checked={values.phone}
              onChange={(phone) => set({ phone })}
            />
          </>,
        )}
      </div>
    </div>
  )
}
