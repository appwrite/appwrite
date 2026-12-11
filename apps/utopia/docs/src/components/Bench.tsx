// Rust against PHP, as every benchmark on the site shows it: one way to word Rust's advantage, one log scale for
// spreads, one pair of bars for a single benchmark, and one footnote on where a run was recorded. Rust is the
// orange of --rust and PHP the violet of --php everywhere; the multiplier is PHP's time over Rust's.

import type { ReactNode } from 'react'
import { bytes, commitUrl, duration, times, type Bench, type Timing } from '@/lib/docs'
import { absolute, day } from '@/lib/time'

/** How close to PHP a benchmark bound by shared work must come to count as parity (`compat bench`'s gate). */
const PARITY = 0.95

/** Rust's advantage in words: `2.7× faster`, `8% faster` within 10%, `4% slower`. */
export function advantage(x: number, words: readonly [string, string] = ['faster', 'slower']) {
  const v = x >= 1 ? x : 1 / x
  return `${v < 1.1 ? `${Math.max(1, Math.round((v - 1) * 100))}%` : times(v)} ${x >= 1 ? words[0] : words[1]}`
}

/** A multiplier set large: the figure in the title face, its `×` smaller beside it. */
export function Multiplier({ x, className = '' }: { x: number; className?: string }) {
  const text = times(x)
  return (
    <span className={`title tabular-nums ${className}`}>
      {text.slice(0, -1)}
      <span className="ml-[0.04em] text-[0.62em] text-muted-foreground">×</span>
    </span>
  )
}

/** A decade tick's label: `1×`, `10×`, `1,000×`. */
export const tick = (d: number) => `${d.toLocaleString('en-US')}×`

/** A log scale from a little under parity to a little past the largest value, with its decade ticks. */
function scale(values: number[], floor = 0.7, ceiling = 12) {
  const lo = Math.log10(Math.min(floor, ...values))
  const hi = Math.log10(Math.max(ceiling, ...values) * 1.35)
  const at = (x: number) => ((Math.log10(x) - lo) / (hi - lo)) * 100
  const ticks = [1, 10, 100, 1000, 10000].filter((d) => Math.log10(d) > lo && Math.log10(d) < hi)
  return { at, ticks }
}

/**
 * Every benchmark's speedup as a tick on one log scale (a rug), parity (`1×`, where PHP and Rust tie) marked,
 * and the geometric mean in the accent (or, with `peak`, the fastest): the spread behind a single figure. With
 * `cap`, the few past it are pinned at the end of the scale and counted, so one outlier does not squeeze the rest.
 */
export function Spread({ values, mean, cap, peak = false, className = '' }: { values: number[]; mean: number; cap?: number; peak?: boolean; className?: string }) {
  const mark = peak ? Math.max(...values) : mean
  const over = cap ? values.filter((v) => v > cap) : []
  const { at, ticks } = scale(cap ? values.map((v) => Math.min(v, cap)) : values, 0.7, cap ?? 12)
  const end = cap ? at(cap) + (100 - at(cap)) / 2 : 0
  return (
    <div className={`relative h-[34px] ${className}`} role="img" aria-label={`${values.length} benchmarks from ${times(Math.min(...values))} to ${times(Math.max(...values))}, geometric mean ${times(mean)}`}>
      <div className="absolute inset-x-0 top-[13px] h-px bg-border" />
      {ticks.map((d) => (
        <div key={d} className="absolute top-[9px] h-[9px] w-px bg-ring" style={{ left: `${at(d)}%` }}>
          <span className={`absolute top-[14px] left-0 font-mono text-[9.5px] whitespace-nowrap text-muted-foreground tabular-nums ${d === 1 ? '' : '-translate-x-1/2'}`}>{tick(d)}</span>
        </div>
      ))}
      {values.map((v, i) =>
        cap && v > cap ? null : <span key={i} className="absolute top-[7px] h-[13px] w-px bg-rust opacity-55" style={{ left: `${at(v)}%` }} />,
      )}
      {over.length ? (
        <div className="absolute top-[7px] h-[13px]" style={{ left: `${end}%` }} title={`${over.length} past ${times(cap!)}: ${over.map((v) => times(v)).join(', ')}`}>
          <span className="absolute inset-y-0 w-px bg-rust" />
          <span className="absolute inset-y-0 left-[3px] w-px bg-rust/60" />
          <span className="absolute -top-[13px] left-0 -translate-x-1/4 font-mono text-[9.5px] whitespace-nowrap text-muted-foreground tabular-nums">+{over.length}</span>
        </div>
      ) : null}
      <span className="absolute top-[2px] size-[7px] -translate-x-1/2 rotate-45 bg-highlight" style={{ left: `${at(Math.min(mark, cap ?? mark))}%` }} title={peak ? `Fastest: ${times(mark)}` : `Geometric mean: ${times(mean)}`} />
    </div>
  )
}

/** One library's range on a shared log scale: its slowest to fastest benchmark, and its mean as a square. A range past `cap` runs off the end in an arrow. */
export function Range({ range, mean, at, cap = Infinity }: { range: [number, number]; mean: number; at: (x: number) => number; cap?: number }) {
  const [lo, hi] = [at(range[0]), at(Math.min(range[1], cap))]
  const clipped = range[1] > cap
  return (
    <div className="relative h-4">
      <span className="absolute top-1/2 h-px -translate-y-1/2 bg-rust/60" style={{ left: `${lo}%`, width: `${Math.max(0.6, hi - lo)}%` }} />
      <span className="absolute top-1/2 h-[7px] w-px -translate-y-1/2 bg-rust/60" style={{ left: `${lo}%` }} />
      {clipped ? (
        <span className="absolute top-1/2 size-[5px] -translate-x-full -translate-y-1/2 rotate-45 border-t border-r border-rust/80" style={{ left: `${hi}%` }} />
      ) : (
        <span className="absolute top-1/2 h-[7px] w-px -translate-y-1/2 bg-rust/60" style={{ left: `${hi}%` }} />
      )}
      <span className="absolute top-1/2 size-[9px] -translate-x-1/2 -translate-y-1/2 bg-rust" style={{ left: `${at(Math.min(mean, cap))}%` }} />
    </div>
  )
}

/** The shared log scale of a list of ranges, up to `cap`: decade ticks, parity (`1×`) among them. */
export function rangeScale(values: number[], cap = Infinity) {
  return scale(values.map((v) => Math.min(v, cap)), 0.8, Math.min(20, cap))
}

/** A figure of a plate: its label, the figure, and what it means. */
export function Figure({ label, children, note }: { label: ReactNode; children: ReactNode; note?: ReactNode }) {
  return (
    <div className="grid content-start gap-2 p-5">
      <span className="label text-muted-foreground">{label}</span>
      <div className="flex items-baseline gap-2 text-[38px] leading-none">{children}</div>
      {note ? <span className="text-[12.5px] leading-snug text-muted-foreground">{note}</span> : null}
    </div>
  )
}

/** Figures side by side, sharing hairlines like the cells of a printed table. */
export function Plate({ children, className = '' }: { children: ReactNode; className?: string }) {
  return <div className={`grid border border-border bg-card sm:grid-cols-2 lg:grid-cols-4 [&>*]:border-border max-sm:[&>*+*]:border-t sm:[&>*:nth-child(n+3)]:border-t lg:[&>*:nth-child(n+3)]:border-t-0 sm:[&>*:nth-child(even)]:border-l lg:[&>*+*]:border-l ${className}`}>{children}</div>
}

/** Two bars on one scale: PHP's value and Rust's, each with its number. */
function Bars({ php, rust, format, hint }: { php: number; rust: number; format: (v: number) => string; hint?: { php?: string; rust?: string } }) {
  const max = Math.max(php, rust) || 1
  const row = (who: 'PHP' | 'Rust', v: number, color: string, title?: string) => (
    <div className="grid grid-cols-[2.5rem_minmax(0,1fr)_4.6rem] items-center gap-3" title={title ? `${who}: ${title}` : undefined}>
      <span className="font-mono text-[10.5px] tracking-[0.06em] text-muted-foreground uppercase">{who}</span>
      <span className="h-[7px] bg-muted">
        <span className={`block h-full ${color}`} style={{ width: `${Math.max(0.8, (v / max) * 100)}%` }} />
      </span>
      <span className="text-right font-mono text-[12px] text-ink-soft tabular-nums">{format(v)}</span>
    </div>
  )
  return (
    <div className="grid gap-1.5">
      {row('PHP', php, 'bg-php', hint?.php)}
      {row('Rust', rust, 'bg-rust', hint?.rust)}
    </div>
  )
}

/** Rust's allocations per call, which only its counting allocator sees. */
function allocations(t: Timing) {
  if (t.allocations === undefined) return null
  const n = t.allocations
  return `${n < 0.05 ? 0 : n < 10 ? n.toFixed(1) : Math.round(n)} allocations, ${bytes(t.bytes ?? 0)} per call`
}

/** The verdict of one benchmark: the multiplier, and what it means against the benchmark's goal. */
function Verdict({ r }: { r: Bench['results'][number] }) {
  const x = r.speedup
  const parity = !!r.bound && x >= PARITY && x < 1.1
  const tone = r.compat ? 'text-muted-foreground' : x >= 1 || parity ? 'text-ok-ink' : 'text-highlight'
  return (
    <div className="grid justify-items-start gap-0.5 lg:justify-items-end">
      <span className={`text-[30px] leading-none ${tone}`}>
        <Multiplier x={x >= 1 ? x : 1 / x} />
      </span>
      <span className="font-mono text-[10.5px] tracking-[0.06em] text-muted-foreground uppercase">{parity ? 'at parity' : x >= 1 ? 'faster' : 'slower'}</span>
    </div>
  )
}

/** Each benchmark of a run: what it does, PHP's and Rust's time per call, the multiplier, then CPU and memory. */
export function Results({ bench }: { bench: Bench }) {
  return (
    <div className="border border-border bg-card">
      {bench.results.map((r) => {
        const cpu = r.php.cpu && r.rust.cpu ? r.php.cpu / r.rust.cpu : null
        return (
          <article key={r.name} id={`bench.${r.name}`} className="grid scroll-mt-24 gap-x-10 gap-y-4 border-b border-border px-5 py-5 last:border-b-0 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.1fr)_6.5rem]">
            <div className="grid content-start gap-1.5">
              <code className="font-mono text-[13px] font-medium text-foreground">{r.name}</code>
              {r.description ? <p className="m-0 text-[13px] leading-relaxed text-muted-foreground">{r.description}</p> : null}
              {r.bound ? (
                <p className="m-0 text-[12px] text-muted-foreground" title="Bound by work both runtimes wait on equally: the goal is parity with PHP, not a win">
                  <span className="label mr-1.5 text-ink-soft">Bound</span>
                  {r.bound}
                </p>
              ) : null}
              {r.compat ? (
                <p className="m-0 text-[12px] text-muted-foreground" title="Times a PHP-compatibility codec no Rust hot path uses: published, never gated, left out of the means">
                  <span className="label mr-1.5 text-ink-soft">Compat</span>
                  {r.compat}
                </p>
              ) : null}
            </div>
            <div className="grid content-start gap-2">
              <span className="label text-muted-foreground">Time per call</span>
              <Bars php={r.php.ns} rust={r.rust.ns} format={duration} hint={{ php: `samples from ${duration(r.php.min)} to ${duration(r.php.max)}`, rust: `samples from ${duration(r.rust.min)} to ${duration(r.rust.max)}` }} />
            </div>
            <Verdict r={r} />
            {cpu || r.php.peak !== undefined || allocations(r.rust) ? (
              <dl className="m-0 flex flex-wrap gap-x-7 gap-y-1.5 border-t border-dashed border-border pt-3 font-mono text-[11px] text-muted-foreground lg:col-span-3">
                {cpu ? (
                  <div className="flex gap-2">
                    <dt>CPU per call</dt>
                    <dd className="m-0 text-ink-soft tabular-nums">
                      {duration(r.php.cpu!)} → {duration(r.rust.cpu!)} <span className="text-muted-foreground">({advantage(cpu, ['less', 'more'])})</span>
                    </dd>
                  </div>
                ) : null}
                {r.php.peak !== undefined && r.rust.peak !== undefined ? (
                  <div className="flex gap-2">
                    <dt>Peak heap</dt>
                    <dd className="m-0 text-ink-soft tabular-nums">
                      {bytes(r.php.peak)} → {bytes(r.rust.peak)}
                    </dd>
                  </div>
                ) : null}
                {allocations(r.rust) ? (
                  <div className="flex gap-2">
                    <dt>Rust</dt>
                    <dd className="m-0 text-ink-soft tabular-nums">{allocations(r.rust)}</dd>
                  </div>
                ) : null}
              </dl>
            ) : null}
          </article>
        )
      })}
    </div>
  )
}

/** When and where a run was recorded, and the commit it timed. */
export function Recorded({ bench }: { bench: Bench }) {
  const env = bench.environment
  return (
    <span className="text-[12.5px] text-muted-foreground">
      Recorded{' '}
      <time dateTime={env.date} title={absolute(env.date)} className="text-foreground">
        {day(env.date)}
      </time> on {env.machine.cpu || env.machine.arch}, at commit{' '}
      <a href={commitUrl(env.commit)} target="_blank" rel="noopener" className="font-mono text-ink-soft hover:text-highlight">
        {env.commit}
      </a>
    </span>
  )
}

/** The environment a run was recorded in, and how to read its CPU and memory numbers. */
export function Footnote({ bench }: { bench: Bench }) {
  const env = bench.environment
  const where = env.rust.image
    ? env.php.kernel && env.php.kernel === env.rust.kernel
      ? `both in Linux containers on one Docker network (kernel ${env.php.kernel})`
      : 'both in Linux containers'
    : 'PHP in a container, Rust on the host'
  const measured = bench.results.some((r) => r.php.cpu !== undefined)
  return (
    <div className="grid gap-1.5 border-t border-border pt-4 text-[12px] leading-relaxed text-muted-foreground">
      <p className="m-0">
        {env.machine.cpu || env.machine.arch} ({env.machine.os} host) · PHP {env.php.version}
        {env.php.opcache ? `, opcache, JIT ${env.php.jit || 'off'}` : ', no opcache'} · {env.rust.version.split(' (')[0]}, {env.rust.profile} build · {where}. Each benchmark is the
        median of {bench.results[0]?.rust.samples ?? 15} samples.
      </p>
      <p className="m-0">
        {measured
          ? 'CPU per call is the driver process’s CPU time over the samples. Peak heap is the most heap the samples held, from PHP’s Zend allocator and Rust’s global allocator; they count differently, so read it as an order of magnitude. Memory is each driver’s peak resident memory, runtime included. '
          : 'This run predates the CPU and memory measurements. '}
        Timings depend on the machine: compare the runtimes, not the numbers across machines.
      </p>
    </div>
  )
}

/** The legend for PHP against Rust. */
export function Legend() {
  return (
    <span className="inline-flex items-center gap-4 font-mono text-[10.5px] tracking-[0.06em] text-muted-foreground uppercase">
      <span className="inline-flex items-center gap-1.5">
        <span className="h-[7px] w-3 bg-php" /> PHP
      </span>
      <span className="inline-flex items-center gap-1.5">
        <span className="h-[7px] w-3 bg-rust" /> Rust
      </span>
    </span>
  )
}
