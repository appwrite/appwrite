import { useState, type ReactNode } from 'react'
import type { Models } from '@appwrite.io/console'
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from '@/components/ui/accordion'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { CopyableId } from '@/components/global/shared/CopyableId'
import { DateTooltip } from '@/components/global/shared/DateTooltip'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import { LevelBadge } from './IssueBadges'

/** The shapes the ingest worker stores, after Sentry's event payload. */
type Frame = {
  filename?: string
  abs_path?: string
  function?: string
  module?: string
  lineno?: number
  colno?: number
  in_app?: boolean
  context_line?: string
  pre_context?: string[]
  post_context?: string[]
}

type Exception = {
  type?: string
  value?: string
  module?: string
  mechanism?: { type?: string; handled?: boolean }
  stacktrace?: { frames?: Frame[] }
}

type Breadcrumb = {
  timestamp?: string | number
  type?: string
  category?: string
  level?: string
  message?: string
  data?: Record<string, unknown>
}

type Request = {
  url?: string
  method?: string
  query_string?: string
  headers?: Record<string, string>
}

const HEAD_CLASS =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'
const CELL_CLASS =
  'px-4 py-3 align-top font-mono text-[13px] break-all whitespace-normal'

function KeyValueTable({ rows }: { rows: [string, ReactNode][] }) {
  const t = useT()
  return (
    <div className="rounded-lg border border-border overflow-hidden">
      <Table className="table-fixed w-full">
        <TableHeader>
          <TableRow className="hover:bg-transparent border-b border-border">
            <TableHead className={cn('w-[35%]', HEAD_CLASS)}>
              {t('Key')}
            </TableHead>
            <TableHead className={HEAD_CLASS}>{t('Value')}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {rows.map(([key, value]) => (
            <TableRow key={key}>
              <TableCell className={CELL_CLASS}>{key}</TableCell>
              <TableCell className={cn('min-w-0', CELL_CLASS)}>
                {value}
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  )
}

function FrameRow({ frame, crashed }: { frame: Frame; crashed: boolean }) {
  const t = useT()
  // The frame that raised starts open, as do frames that carry source.
  const [open, setOpen] = useState(crashed && !!frame.context_line)
  const hasSource = !!frame.context_line
  const location = [frame.lineno, frame.colno]
    .filter((n) => n != null)
    .join(':')
  return (
    <div
      className={cn(
        'border-b border-border last:border-b-0',
        frame.in_app === false && 'bg-muted/30',
      )}
    >
      <button
        type="button"
        className="flex w-full flex-wrap items-baseline gap-x-2 gap-y-0.5 px-3 py-2.5 text-start disabled:cursor-default"
        disabled={!hasSource}
        onClick={() => setOpen((value) => !value)}
      >
        <span
          className={cn(
            'font-mono text-[12px] break-all',
            frame.in_app === false
              ? 'text-muted-foreground'
              : 'font-medium text-foreground',
          )}
        >
          {frame.filename ||
            frame.abs_path ||
            frame.module ||
            t('Unknown file')}
        </span>
        {location ? (
          <span className="shrink-0 font-mono text-[11px] text-muted-foreground">
            {location}
          </span>
        ) : null}
        {frame.function ? (
          <span className="font-mono text-[11px] text-muted-foreground break-all">
            {frame.function}
          </span>
        ) : null}
        {frame.in_app ? (
          <Badge variant="info" className="text-[10px] shrink-0">
            {t('In app')}
          </Badge>
        ) : null}
      </button>
      {open && hasSource ? (
        <pre className="overflow-x-auto border-t border-border bg-background px-3 py-2 font-mono text-[12px] leading-5">
          {(frame.pre_context ?? []).map((line, index) => (
            <div key={`pre-${index}`} className="text-muted-foreground">
              {line || ' '}
            </div>
          ))}
          <div className="-mx-3 bg-destructive/10 px-3 text-foreground">
            {frame.context_line}
          </div>
          {(frame.post_context ?? []).map((line, index) => (
            <div key={`post-${index}`} className="text-muted-foreground">
              {line || ' '}
            </div>
          ))}
        </pre>
      ) : null}
    </div>
  )
}

/** The exception chain, the raised error first, each with its frames nearest the crash first. */
function StackTrace({ exceptions }: { exceptions: Exception[] }) {
  const t = useT()
  const [appOnly, setAppOnly] = useState(true)
  const raisedFirst = [...exceptions].reverse()
  const hasAppFrames = raisedFirst.some((exception) =>
    exception.stacktrace?.frames?.some((frame) => frame.in_app),
  )

  if (raisedFirst.length === 0) {
    return (
      <p className="text-[13px] text-muted-foreground">
        {t('No stack trace available.')}
      </p>
    )
  }

  return (
    <div className="flex flex-col gap-4">
      {hasAppFrames ? (
        <div className="flex justify-end">
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-8 text-[12px]"
            onClick={() => setAppOnly((value) => !value)}
          >
            {appOnly ? t('Show all frames') : t('Show app frames only')}
          </Button>
        </div>
      ) : null}
      {raisedFirst.map((exception, index) => {
        const frames = [...(exception.stacktrace?.frames ?? [])]
          .reverse()
          .filter((frame) => !appOnly || !hasAppFrames || frame.in_app)
        const handled = exception.mechanism?.handled
        return (
          <div key={index} className="flex flex-col gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <p className="font-mono text-[14px] font-semibold text-foreground break-words">
                {exception.type || t('Error')}
              </p>
              {handled === false ? (
                <Badge variant="error" className="text-[10px] shrink-0">
                  {t('Unhandled')}
                </Badge>
              ) : handled === true ? (
                <Badge variant="info" className="text-[10px] shrink-0">
                  {t('Handled')}
                </Badge>
              ) : null}
              {exception.mechanism?.type ? (
                <Badge variant="outline" className="text-[10px] shrink-0">
                  {exception.mechanism.type}
                </Badge>
              ) : null}
            </div>
            {exception.value ? (
              <p className="font-mono text-[13px] text-muted-foreground break-words">
                {exception.value}
              </p>
            ) : null}
            {frames.length > 0 ? (
              <div className="overflow-hidden rounded-lg border border-border bg-card">
                {frames.map((frame, frameIndex) => (
                  <FrameRow
                    key={frameIndex}
                    frame={frame}
                    crashed={index === 0 && frameIndex === 0}
                  />
                ))}
              </div>
            ) : null}
          </div>
        )
      })}
    </div>
  )
}

function Breadcrumbs({ breadcrumbs }: { breadcrumbs: Breadcrumb[] }) {
  const t = useT()
  return (
    <div className="rounded-lg border border-border overflow-hidden">
      <Table className="table-fixed w-full">
        <TableHeader>
          <TableRow className="hover:bg-transparent border-b border-border">
            <TableHead className={cn('w-[30%]', HEAD_CLASS)}>
              {t('Time')}
            </TableHead>
            <TableHead className={cn('w-[20%]', HEAD_CLASS)}>
              {t('Category')}
            </TableHead>
            <TableHead className={HEAD_CLASS}>{t('Message')}</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          {/* Newest first, nearest the error. */}
          {[...breadcrumbs].reverse().map((crumb, index) => {
            const time =
              typeof crumb.timestamp === 'number'
                ? new Date(crumb.timestamp * 1000).toISOString()
                : crumb.timestamp
            return (
              <TableRow key={index}>
                <TableCell className="px-4 py-3 align-top">
                  {time ? (
                    <DateTooltip
                      date={time}
                      className="text-[12px] text-muted-foreground"
                    />
                  ) : (
                    '-'
                  )}
                </TableCell>
                <TableCell className={CELL_CLASS}>
                  {crumb.category || crumb.type || '-'}
                </TableCell>
                <TableCell className={cn('min-w-0', CELL_CLASS)}>
                  {crumb.message ||
                    (crumb.data ? JSON.stringify(crumb.data) : '-')}
                </TableCell>
              </TableRow>
            )
          })}
        </TableBody>
      </Table>
    </div>
  )
}

const entries = (value: object | undefined) =>
  Object.entries(value ?? {}).filter(([, v]) => v !== '' && v != null)

/** One event in full: its exception, breadcrumbs, tags, contexts, user and request. */
export function EventDetails({ event }: { event: Models.ErrorEvent }) {
  const t = useT()
  const exceptions = (event.exception ?? []) as Exception[]
  const breadcrumbs = (event.breadcrumbs ?? []) as Breadcrumb[]
  const request = (event.request ?? {}) as Request
  const tags = entries(event.tags)
  const contexts = entries(event.contexts)
  const extra = entries(event.extra)
  const user = (
    [
      [t('User ID'), event.userId],
      [t('Email'), event.userEmail],
      [t('IP address'), event.ip],
      [t('Country'), event.country],
    ] as [string, string][]
  ).filter(([, value]) => value)
  const device = (
    [
      [
        t('Browser'),
        [event.browser, event.browserVersion].filter(Boolean).join(' '),
      ],
      [
        t('Operating system'),
        [event.os, event.osVersion].filter(Boolean).join(' '),
      ],
      [t('Device'), event.device],
      [t('App version'), event.appVersion],
      [t('Runtime'), event.platform],
      [t('SDK'), [event.sdk, event.sdkVersion].filter(Boolean).join(' ')],
    ] as [string, string][]
  ).filter(([, value]) => value)

  return (
    <Accordion
      type="multiple"
      defaultValue={['exception', 'breadcrumbs', 'tags', 'details']}
      className="w-full"
    >
      <AccordionItem value="exception" className="border-none">
        <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
          {t('Exception')}
        </AccordionTrigger>
        <AccordionContent className="pt-4 overflow-visible">
          {exceptions.length > 0 ? (
            <StackTrace exceptions={exceptions} />
          ) : (
            <p className="font-mono text-[13px] text-foreground break-words">
              {event.message || t('No stack trace available.')}
            </p>
          )}
        </AccordionContent>
      </AccordionItem>

      {breadcrumbs.length > 0 ? (
        <AccordionItem value="breadcrumbs" className="border-none">
          <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
            {t('Breadcrumbs')}
          </AccordionTrigger>
          <AccordionContent className="pt-4 overflow-visible">
            <Breadcrumbs breadcrumbs={breadcrumbs} />
          </AccordionContent>
        </AccordionItem>
      ) : null}

      <AccordionItem value="details" className="border-none">
        <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
          {t('Details')}
        </AccordionTrigger>
        <AccordionContent className="pt-4 overflow-visible">
          <div className="grid grid-cols-1 gap-6 sm:grid-cols-2">
            <div>
              <p className="text-[14px] text-muted-foreground mb-2">
                {t('Event ID')}
              </p>
              <CopyableId id={event.$id} size="sm" />
            </div>
            <div>
              <p className="text-[14px] text-muted-foreground mb-2">
                {t('Level')}
              </p>
              <LevelBadge level={event.level} />
            </div>
            {(
              [
                [t('Environment'), event.environment],
                [t('Release'), event.release],
                [t('Transaction'), event.transaction],
                [t('Culprit'), event.culprit],
                [t('Execution ID'), event.executionId],
                [t('Deployment ID'), event.deploymentId],
              ] as [string, string][]
            )
              .filter(([, value]) => value)
              .map(([label, value]) => (
                <div key={label} className="min-w-0">
                  <p className="text-[14px] text-muted-foreground mb-2">
                    {label}
                  </p>
                  <p className="font-mono text-[13px] text-foreground break-all">
                    {value}
                  </p>
                </div>
              ))}
          </div>
        </AccordionContent>
      </AccordionItem>

      {tags.length > 0 ? (
        <AccordionItem value="tags" className="border-none">
          <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
            {t('Tags')}
          </AccordionTrigger>
          <AccordionContent className="pt-4 overflow-visible">
            <KeyValueTable
              rows={tags.map(([key, value]) => [key, String(value)])}
            />
          </AccordionContent>
        </AccordionItem>
      ) : null}

      {user.length > 0 ? (
        <AccordionItem value="user" className="border-none">
          <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
            {t('User')}
          </AccordionTrigger>
          <AccordionContent className="pt-4 overflow-visible">
            <KeyValueTable rows={user} />
          </AccordionContent>
        </AccordionItem>
      ) : null}

      {request.url || request.method ? (
        <AccordionItem value="request" className="border-none">
          <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
            {t('Request')}
          </AccordionTrigger>
          <AccordionContent className="pt-4 overflow-visible space-y-3">
            <p className="font-mono text-[13px] text-foreground break-all">
              {[request.method?.toUpperCase(), request.url]
                .filter(Boolean)
                .join(' ')}
              {request.query_string ? `?${request.query_string}` : ''}
            </p>
            {entries(request.headers).length > 0 ? (
              <KeyValueTable
                rows={entries(request.headers) as [string, string][]}
              />
            ) : null}
          </AccordionContent>
        </AccordionItem>
      ) : null}

      {device.length > 0 || contexts.length > 0 ? (
        <AccordionItem value="contexts" className="border-none">
          <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
            {t('Contexts')}
          </AccordionTrigger>
          <AccordionContent className="pt-4 overflow-visible space-y-3">
            {device.length > 0 ? <KeyValueTable rows={device} /> : null}
            {contexts.length > 0 ? (
              <CodeBlock
                code={JSON.stringify(Object.fromEntries(contexts), null, 2)}
                language="json"
              />
            ) : null}
          </AccordionContent>
        </AccordionItem>
      ) : null}

      {extra.length > 0 ? (
        <AccordionItem value="extra" className="border-none">
          <AccordionTrigger className="text-[16px] font-medium py-2 cursor-pointer hover:no-underline">
            {t('Additional data')}
          </AccordionTrigger>
          <AccordionContent className="pt-4 overflow-visible">
            <CodeBlock
              code={JSON.stringify(Object.fromEntries(extra), null, 2)}
              language="json"
            />
          </AccordionContent>
        </AccordionItem>
      ) : null}
    </Accordion>
  )
}
