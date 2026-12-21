import { useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import {
  AlertCircle,
  ArrowRight,
  CheckCircle2,
  Globe2,
  Loader2,
  Server,
} from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { useT } from '@/lib/i18n/translate'
import { sdk } from '@/lib/appwrite/sdk'
import { getApexDomain } from '@/lib/utils/proxy-domains'
import {
  findZone,
  reviewDns,
  stageZone,
  type DnsAction,
  type DnsChoice,
  type DnsPlan,
} from '@/lib/domains/dns-plan'
import { ImportZoneDialog } from '../$domainId/ImportZone'

type Props = {
  domain: string
  domainId?: string
  teamId?: string
  ruleId?: string
  onReady?: (ready: boolean) => void
}

export function TransferDnsChoice({
  domain,
  domainId,
  teamId,
  onChange,
}: Props & { onChange: (choice: DnsChoice | null) => void }) {
  const t = useT()
  const [choice, setChoice] = useState<DnsChoice>('keep')
  const [confirmed, setConfirmed] = useState(false)
  const [active, setActive] = useState(false)
  return (
    <section className="rounded-xl border bg-card/50 text-[13px]">
      <div className="space-y-1.5 border-b px-6 py-4">
        <h3 className="text-[15px] font-semibold">{t('DNS hosting')}</h3>
        <p className="text-muted-foreground">
          {t(
            'Transferring registration keeps your current nameservers. Choose where DNS will run before you start.',
          )}
        </p>
      </div>
      <div className="space-y-4 p-6">
        <div
          role="radiogroup"
          aria-label={t('DNS provider')}
          className="grid gap-3 sm:grid-cols-2"
        >
          {(['keep', 'appwrite'] as const).map((value) => {
            const Icon = value === 'keep' ? Globe2 : Server
            return (
              <label
                key={value}
                className={
                  'flex cursor-pointer gap-3 rounded-lg border p-4 ' +
                  (choice === value ? 'border-foreground/70 bg-muted/40' : '')
                }
              >
                <Icon className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
                <span className="flex-1">
                  <strong className="font-medium">
                    {value === 'keep'
                      ? t('Keep my provider')
                      : t('Move DNS to Appwrite')}
                  </strong>
                  <span className="mt-1 block text-xs leading-5 text-muted-foreground">
                    {value === 'keep'
                      ? t(
                          'Keep your website and mail with the current DNS service.',
                        )
                      : t(
                          'Review a copy of your zone and verify delegation first.',
                        )}
                  </span>
                </span>
                <input
                  type="radio"
                  name="dns-provider"
                  className="size-4 accent-current"
                  checked={choice === value}
                  onChange={() => {
                    setChoice(value)
                    setConfirmed(false)
                    setActive(false)
                    onChange(null)
                  }}
                />
              </label>
            )
          })}
        </div>
        {choice === 'keep' ? (
          <p className="flex items-start gap-2 rounded-lg bg-amber-500/10 p-3 text-amber-800 dark:text-amber-300">
            <AlertCircle className="mt-0.5 size-4 shrink-0" />
            {t(
              'Some registrars stop hosting DNS when you leave. Check with your provider first to avoid interrupting your website or email.',
            )}
          </p>
        ) : (
          <DnsReview
            domain={domain}
            domainId={domainId}
            teamId={teamId}
            onReady={(ready) => {
              setActive(ready)
              setConfirmed(false)
              onChange(null)
            }}
          />
        )}
        {(choice === 'keep' || active) && (
          <label className="flex items-start gap-2">
            <Checkbox
              className="mt-0.5"
              checked={confirmed}
              onCheckedChange={(v) => {
                setConfirmed(v === true)
                onChange(v === true ? choice : null)
              }}
            />
            {choice === 'keep'
              ? t('I confirmed my DNS service will continue after transfer.')
              : t(
                  'I verified website and mail delivery on the new nameservers.',
                )}
          </label>
        )}
      </div>
    </section>
  )
}

export function DnsReview({
  domain,
  domainId,
  teamId,
  ruleId,
  onReady,
}: Props) {
  const t = useT()
  const cache = useQueryClient()
  const [id, setId] = useState(domainId)
  const [plan, setPlan] = useState<DnsPlan>()
  const [mode, setMode] = useState<DnsAction>(ruleId ? 'connect' : 'prepare')
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  const [approved, setApproved] = useState(false)
  const [importing, setImporting] = useState(false)
  const [submitted, setSubmitted] = useState(false)
  const routing = !!ruleId
  const changes = plan?.rows.filter((row) => row.change !== 'keep') ?? []
  const removed = changes.filter((row) => row.change === 'remove')
  const rows = routing ? changes : (plan?.rows ?? [])
  const approval = plan?.state === 'switch' || plan?.state === 'review'
  const run = async (
    action: DnsAction,
    revision?: string,
    content?: string,
  ) => {
    if (pending) return
    setPending(true)
    setError('')
    setApproved(false)
    setMode(action)
    onReady?.(false)
    setPlan(undefined)
    let current = id
    try {
      if (!current && routing) {
        const apex = getApexDomain(domain)
        current = apex ? (await findZone(apex))?.$id : undefined
        if (!current) {
          setPlan({ state: 'external', rows: [], servers: [], observed: [] })
          return
        }
      }
      if (!current && teamId) current = (await stageZone(teamId, domain)).$id
      if (!current) throw new Error(t('Select a managed domain to continue.'))
      setId(current)
      if (content) {
        await sdk.forConsole.domains.updateZone({ domainId: current, content })
        setImporting(false)
      }
      const result = await reviewDns(current, action, revision, ruleId)
      if (result.state === 'propagating') setSubmitted(true)
      if (result.state === 'active') {
        const verified = await sdk.forConsole.domains.verifyNameservers({
          domainId: current,
        })
        if (verified.nameservers !== 'Appwrite')
          throw new Error(
            t('Delegation is still propagating. Check again in a few minutes.'),
          )
        onReady?.(true)
      }
      setPlan(result)
    } catch (e) {
      setImporting(false)
      setError(
        e instanceof Error
          ? e.message
          : t('DNS review failed. Check your zone and try again.'),
      )
    } finally {
      setPending(false)
      for (const queryKey of [
        ['domains', 'organization'],
        ['domain', current],
        ['dns-records', 'domain', current],
        ['zone', 'domain', current],
      ])
        void cache.invalidateQueries({ queryKey })
    }
  }
  return (
    <section className="space-y-3 rounded-lg border bg-background p-4 text-[13px]">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0">
          <h4 className="font-medium">
            {routing ? t('Product routing') : t('Review DNS migration')}
          </h4>
          <p className="mt-1 break-all font-mono text-xs text-muted-foreground">
            {domain}
          </p>
        </div>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={pending || !domain}
          onClick={() =>
            void run(routing ? 'connect' : submitted ? 'migrate' : 'prepare')
          }
        >
          {pending && <Loader2 className="size-4 animate-spin" />}
          {routing
            ? t('Review connection')
            : submitted
              ? t('Check delegation')
              : id
                ? t('Review zone')
                : t('Prepare zone')}
        </Button>
      </div>
      {!plan && !error && (
        <p className="text-muted-foreground">
          {routing
            ? t(
                'Check for conflicts before pointing this hostname to Appwrite. Other hostnames keep their destinations.',
              )
            : t(
                'Prepare the zone without changing traffic. Import your provider’s zone file, then compare the records before switching.',
              )}
        </p>
      )}
      {error && (
        <p
          role="alert"
          className="rounded-md bg-destructive/10 p-3 text-destructive"
        >
          {error}
        </p>
      )}
      {plan?.state === 'external' && (
        <p>
          {t(
            'DNS is hosted externally. Follow the record instructions below at your current provider, then verify the connection.',
          )}
        </p>
      )}
      {plan && plan.state !== 'external' && (
        <>
          {!routing && (
            <div className="grid gap-2 rounded-md bg-muted/50 p-3 sm:grid-cols-[1fr_auto_1fr] sm:items-center">
              <div>
                <p className="mb-1 text-xs text-muted-foreground">
                  {t('Current nameservers')}
                </p>
                {plan.observed.map((ns) => (
                  <div key={ns} className="break-all font-mono text-xs">
                    {ns}
                  </div>
                ))}
              </div>
              <ArrowRight className="size-4 text-muted-foreground" />
              <div>
                <p className="mb-1 text-xs text-muted-foreground">
                  {t('Appwrite nameservers')}
                </p>
                {plan.servers.map((ns) => (
                  <div key={ns} className="break-all font-mono text-xs">
                    {ns}
                  </div>
                ))}
              </div>
            </div>
          )}
          {rows.length > 0 && (
            <div className="max-h-64 overflow-auto rounded-md border">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 bg-muted text-muted-foreground">
                  <tr>
                    {['Change', 'Name', 'Type', 'Destination', 'TTL'].map(
                      (h) => (
                        <th key={h} className="p-2 font-medium">
                          {t(h)}
                        </th>
                      ),
                    )}
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row, i) => (
                    <tr key={i} className="border-t">
                      <td
                        className={
                          'p-2 font-medium ' +
                          (row.change === 'remove'
                            ? 'text-destructive'
                            : row.change === 'add'
                              ? 'text-emerald-600 dark:text-emerald-400'
                              : 'text-muted-foreground')
                        }
                      >
                        {t(
                          row.change === 'remove'
                            ? 'Remove'
                            : row.change === 'add'
                              ? 'Add'
                              : 'Keep',
                        )}
                      </td>
                      <td className="p-2 font-mono">{row.name}</td>
                      <td className="p-2">{row.type}</td>
                      <td className="max-w-60 break-words p-2 font-mono">
                        {row.target === 'appwrite-cdn'
                          ? t('Appwrite CDN')
                          : [row.priority, row.weight, row.port, row.value]
                              .filter((v) => v != null)
                              .join(' ')}
                      </td>
                      <td className="p-2">{row.ttl}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {approval && (
            <>
              {removed.length > 0 && (
                <p className="text-amber-700 dark:text-amber-300">
                  {t(
                    'Removing the listed destinations can interrupt existing traffic. Save a copy before continuing.',
                  )}
                </p>
              )}
              <label className="flex items-start gap-2">
                <Checkbox
                  className="mt-0.5"
                  checked={approved}
                  onCheckedChange={(v) => setApproved(v === true)}
                />
                {plan.state === 'switch'
                  ? t(
                      'I compared the complete zone with my provider, including mail, child zones and DNSSEC.',
                    )
                  : t('I approve these exact changes.')}
              </label>
              <Button
                type="button"
                size="sm"
                disabled={!approved || !plan.revision || pending || submitted}
                onClick={() => void run(mode, plan.revision)}
              >
                {plan.state === 'switch'
                  ? t('Switch nameservers')
                  : routing
                    ? mode === 'disconnect'
                      ? t('Remove managed routing')
                      : t('Apply routing')
                    : t('Update staged zone')}
              </Button>
            </>
          )}
          {(plan.state === 'applied' ||
            plan.state === 'unchanged' ||
            plan.state === 'active') && (
            <p
              role="status"
              className="flex gap-2 text-emerald-700 dark:text-emerald-400"
            >
              <CheckCircle2 className="size-4 shrink-0" />
              {plan.state === 'active'
                ? t('Appwrite delegation verified.')
                : routing
                  ? mode === 'disconnect'
                    ? t('No managed routes remain for this binding.')
                    : t('DNS is configured. Verify this hostname to check TLS.')
                  : t(
                      'Zone staged. Your current DNS provider is still serving traffic.',
                    )}
            </p>
          )}
          {plan.state === 'manual' && (
            <p>
              {t(
                'DNS checks passed. Compare every record with your provider, then set the Appwrite nameservers at your current registrar. Check delegation after propagation.',
              )}
            </p>
          )}
          {(plan.state === 'propagating' ||
            (submitted && plan.state === 'switch')) && (
            <p>
              {t(
                'Switch submitted. Keep the old provider active and check delegation again after propagation.',
              )}
            </p>
          )}
          {routing &&
            mode === 'connect' &&
            (plan.state === 'applied' || plan.state === 'unchanged') && (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => void run('disconnect')}
              >
                {t('Review removal')}
              </Button>
            )}
        </>
      )}
      {!routing && id && !pending && !submitted && plan?.state !== 'active' && (
        <div className="flex flex-wrap gap-2">
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => setImporting(true)}
          >
            {t('Import zone file')}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void run('migrate')}
          >
            {t('Check delegation and DNSSEC')}
          </Button>
        </div>
      )}
      <ImportZoneDialog
        open={importing}
        onOpenChange={setImporting}
        onImport={(content) => void run('prepare', undefined, content)}
        isLoading={pending}
      />
    </section>
  )
}
