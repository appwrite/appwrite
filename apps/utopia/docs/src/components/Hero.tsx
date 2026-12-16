import { Link } from '@tanstack/react-router'
import { ArrowRight, ArrowUpRight } from 'lucide-react'
import type { ReactNode } from 'react'
import { Spread } from './Bench'
import { Circuit } from './Circuit'
import { CodeBlock, CopyButton } from './Code'
import { Factory, type Plan } from './Factory'
import { shortLines } from './Size'
import { STATUSES, formatCount, progress, times, type Index, type Status } from '@/lib/docs'

// The user-agent guide's first example, compiled and run in CI, beside the PHP Appwrite calls: the
// extension answers that PHP from the same crate.
const RUST = `use utopia_user_agent::UserAgent;

let agent = UserAgent::parse(
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.6478.127 Safari/537.36",
);
let client = agent.client();

assert!(client.is_browser());
assert_eq!(client.name.as_deref(), Some(&b"Chrome"[..]));
assert_eq!(client.version.as_deref(), Some(&b"126.0"[..]));`

const PHP = `use Utopia\\UserAgent\\UserAgent;

$agent = UserAgent::parse('Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.6478.127 Safari/537.36');
$client = $agent->client();

var_dump($client->isBrowser()); // bool(true)
echo $client->name, "\\n";      // Chrome
echo $client->version, "\\n";   // 126.0`

/** What the libraries give you, each a claim the site and the repository back up. */
const VALUES = [
  {
    title: 'One problem per crate',
    text: 'Depend on a DSN parser without pulling in an image library. Each crate is small and documents its own API.',
  },
  {
    title: 'Same API as PHP',
    text: 'Each crate keeps the shape of its Utopia PHP library, so code and knowledge move across with it.',
  },
  {
    title: 'Examples that run',
    text: 'Every guide example is a complete program, compiled and run in CI, so what you copy works.',
  },
  {
    title: 'Running in Appwrite',
    text: "Appwrite's PHP extension serves these crates as the PHP classes Appwrite already calls, under its full test suite.",
  },
]

const CELL: Record<Status, string> = { rust: 'bg-ok', partial: 'bg-progress', switchable: 'bg-started', planned: 'bg-ring' }

/** One figure of the hero's plate: a numbered label, the figure and its words, a small drawing of it, and a line on where it comes from. */
function Metric({ n, label, to, search, figure, words, drawing, note }: { n: number; label: string; to: '/benchmarks' | '/libraries'; search?: Record<string, string>; figure: ReactNode; words: ReactNode; drawing: ReactNode; note: ReactNode }) {
  return (
    <Link to={to} search={search} className="group relative grid min-w-0 grid-rows-[auto_auto_44px_auto] content-start gap-4 px-6 pt-5 pb-6 text-left transition-colors hover:bg-card">
      <span className="flex items-center justify-between">
        <span className="label flex items-center gap-2.5 text-muted-foreground">
          <span className="text-highlight tabular-nums">{String(n).padStart(2, '0')}</span>
          {label}
        </span>
        <ArrowUpRight className="size-3.5 text-transparent transition-colors group-hover:text-highlight" />
      </span>
      <span className="flex items-end gap-3">
        <span className="title text-[50px] leading-[0.86] tracking-[-0.045em] tabular-nums">{figure}</span>
        <span className="pb-0.5 text-[13.5px] leading-[1.25] text-ink-soft">{words}</span>
      </span>
      <span className="self-center">{drawing}</span>
      <span className="text-[12.5px] leading-snug text-muted-foreground">{note}</span>
    </Link>
  )
}

/**
 * The hero's plate of figures, each drawn as well as counted: how much faster the crates run than PHP (every
 * benchmark on a log scale), how many libraries are on Rust (one cell per library), how many of Appwrite's PHP
 * classes Rust serves (their share), and how much Rust there is (code against comments).
 */
function Metrics({ index }: { index: Index }) {
  const p = progress(index.libraries)
  const php = index.libraries.filter((l) => l.php)
  const count = (s: Status) => php.filter((l) => l.status === s).length
  const cells = STATUSES.flatMap((s) => php.filter((l) => l.status === s).map((l) => ({ slug: l.slug, title: l.title, status: s })))
  const classes = index.classes.rust + index.classes.php
  const share = classes ? index.classes.rust / classes : 0
  const lines = index.size.rust
  const published = index.libraries.filter((l) => l.rust)
  const crates = published.length
  const items = published.reduce((n, l) => n + l.counts.items, 0) || 1
  const documented = published.reduce((n, l) => n + l.counts.documented, 0)
  const b = index.bench
  return (
    <div className="relative mx-auto grid w-full max-w-[1100px] border-y border-foreground bg-background sm:grid-cols-2 lg:grid-cols-4 [&>*]:border-border max-sm:[&>*+*]:border-t sm:max-lg:[&>*:nth-child(n+3)]:border-t sm:[&>*:nth-child(even)]:border-l lg:[&>*+*]:border-l">
      {b ? (
        <Metric
          n={1}
          label="Speed"
          to="/benchmarks"
          figure={
            <>
              {times(b.typical).slice(0, -1)}
              <span className="text-[0.56em] text-muted-foreground">×</span>
            </>
          }
          words={
            <>
              faster
              <br />
              than PHP
            </>
          }
          drawing={<Spread values={b.crates.map((c) => c.speedup)} mean={b.typical} label="Median crate" of="crates" />}
          note={
            <>
              The median of {b.libraries} crates, each benchmarked against the same library in PHP. They range from {times(b.crates[0].speedup)} to {times(b.crates[b.crates.length - 1].speedup)}, and Rust is faster in {b.faster} of {b.benchmarks} benchmarks.
            </>
          }
        />
      ) : null}
      <Metric
        n={b ? 2 : 1}
        label="Libraries"
        to="/libraries"
        figure={
          <>
            {p.rust}
            <span className="text-[0.56em] text-muted-foreground">/{p.total}</span>
          </>
        }
        words={
          <>
            libraries
            <br />
            in Rust
          </>
        }
        drawing={
          <span className="grid max-w-[260px] grid-cols-[repeat(18,minmax(0,1fr))] gap-[3px]" role="img" aria-label={`${count('rust')} complete, ${count('partial')} in progress, ${count('switchable')} ready to switch on, ${count('planned')} planned`}>
            {cells.map((c) => (
              <span key={c.slug} className={`aspect-square ${CELL[c.status]}`} title={c.title} />
            ))}
          </span>
        }
        note={
          <>
            {count('rust')} complete, {count('partial')} in progress{count('switchable') ? `, ${count('switchable')} ready to switch on` : ''} and {count('planned')} planned. One square per library.
          </>
        }
      />
      <Metric
        n={b ? 3 : 2}
        label="In Appwrite"
        to="/libraries"
        search={{ sort: 'status' }}
        figure={formatCount(index.classes.rust)}
        words={
          <>
            classes Appwrite
            <br />
            runs on Rust
          </>
        }
        drawing={
          <span className="grid gap-1.5" role="img" aria-label={`${Math.round(share * 100)}% of ${formatCount(classes)} classes`}>
            <span className="flex h-[7px] bg-php/25">
              <span className="block h-full bg-rust" style={{ width: `${share * 100}%` }} />
            </span>
            <span className="flex justify-between font-mono text-[9.5px] text-muted-foreground tabular-nums">
              <span>{Math.round(share * 100)}% on Rust</span>
              <span>{formatCount(index.classes.php)} to go</span>
            </span>
          </span>
        }
        note={<>Appwrite loads the crates through its PHP extension, so its existing code runs on Rust unchanged.</>}
      />
      <Metric
        n={b ? 4 : 3}
        label="Open source"
        to="/libraries"
        search={{ sort: 'lines' }}
        figure={shortLines(lines.total)}
        words={
          <>
            lines
            <br />
            of Rust
          </>
        }
        drawing={
          <span className="grid gap-1.5" role="img" aria-label={`${formatCount(lines.code)} lines of code, ${formatCount(lines.comments)} of comments`}>
            <span className="flex h-[7px] gap-px">
              <span className="block h-full bg-ink-soft" style={{ width: `${(lines.code / lines.total) * 100}%` }} />
              <span className="block h-full bg-ink-soft/40" style={{ width: `${(lines.comments / lines.total) * 100}%` }} />
              <span className="block h-full bg-muted" style={{ width: `${(lines.blank / lines.total) * 100}%` }} />
            </span>
            <span className="flex justify-between font-mono text-[9.5px] text-muted-foreground tabular-nums">
              <span>{shortLines(lines.code)} code</span>
              <span>{shortLines(lines.comments)} docs</span>
            </span>
          </span>
        }
        note={
          <>
            Across {crates} crates published on crates.io, with {Math.floor((documented / items) * 100)}% of their {formatCount(items)} public APIs documented.
          </>
        }
      />
    </div>
  )
}

/** The home page's opening: the claim and how to start, the figures, Appwrite drawn as the board the crates build, one API in both languages, and what the libraries give you. */
export function Hero({ index, factory }: { index: Index; factory: Plan | null }) {
  const start = index.libraries.find((l) => l.slug === 'user-agent' && l.rust)
  const install = `cargo add ${start?.rust?.name ?? 'utopia-user-agent'}`
  return (
    <section className="grid grid-cols-[minmax(0,1fr)] gap-20 pt-10 pb-4 sm:pt-16">
      {/* The opening: one centred column (news, claim, pitch, actions, install), the figures, and the board on the same axis below. */}
      <div className="relative grid min-w-0 grid-cols-[minmax(0,1fr)] gap-16">
        <Circuit className="pointer-events-none absolute inset-x-0 top-40 h-[340px] w-full" />
        <div className="relative mx-auto grid w-full max-w-[1000px] min-w-0 grid-cols-[minmax(0,1fr)] justify-items-center gap-7 text-center">
          {index.bench ? (
            <Link
              to="/benchmarks"
              className="group inline-flex h-8 max-w-full items-center gap-2.5 border border-border bg-background/80 pr-2.5 pl-3 font-mono text-[11px] tracking-[0.08em] text-ink-soft uppercase backdrop-blur transition-colors hover:border-ring hover:text-foreground"
            >
              <span className="marker" aria-hidden />
              <span className="truncate">Benchmarks against PHP</span>
              <span className="h-3.5 w-px bg-border" aria-hidden />
              <span className="text-foreground tabular-nums">{times(index.bench.typical)} faster</span>
              <ArrowRight className="size-3 text-muted-foreground transition-transform group-hover:translate-x-0.5 group-hover:text-highlight" />
            </Link>
          ) : null}
          <h1 className="m-0 text-[42px] leading-[1] tracking-[-0.04em] sm:text-[60px] xl:text-[72px]">
            Run at speed of Rust, <br className="hidden sm:block" />
            <span className="text-[1.22em] text-muted-foreground">
              one crate at a time<span className="text-highlight">.</span>
            </span>
          </h1>
          <p className="m-0 max-w-[54ch] text-[17px] leading-relaxed text-ink-soft">
            Small, focused crates for HTTP, validation, authentication, databases, queues and storage. Use one on its own, or combine them to build products, microservices
            and distributed systems. Built and maintained by{' '}
            <a
              href="https://appwrite.io"
              target="_blank"
              rel="noopener"
              className="text-foreground underline decoration-ring decoration-1 underline-offset-[5px] transition-colors hover:text-highlight hover:decoration-highlight"
            >
              Appwrite
            </a>
            , the open-source cloud platform.
          </p>
          <div className="flex min-w-0 flex-wrap items-center justify-center gap-x-6 gap-y-3 pt-1">
            <Link
              to="/libraries"
              className="inline-flex h-11 items-center gap-3 bg-primary px-5 font-mono text-[11.5px] tracking-[0.1em] text-primary-foreground uppercase transition-colors hover:bg-highlight"
            >
              Browse libraries
              <ArrowRight className="size-3.5" />
            </Link>
            <Link
              to="/map"
              className="inline-flex h-11 items-center gap-2 border-b border-foreground font-mono text-[11.5px] tracking-[0.1em] uppercase transition-colors hover:border-highlight hover:text-highlight"
            >
              See the map
            </Link>
          </div>
          <div className="-mt-2 flex max-w-full min-w-0 items-center gap-1 border border-code-border bg-code py-1 pr-1 pl-4 font-mono text-[12.5px] text-zinc-200">
            <span className="text-highlight select-none">$</span>
            <span className="min-w-0 truncate px-2 text-left">{install}</span>
            <CopyButton text={install} label="Copy" kind="install" />
          </div>
        </div>
        <Metrics index={index} />
        {/* The board's drawing keeps room for its shadow below; let the code come up into it on wide screens. */}
        {factory ? (
          <div className="md:-mb-24">
            <Factory plan={factory} libraries={index.libraries} />
          </div>
        ) : null}
      </div>

      <figure className="m-0 grid min-w-0 gap-3">
        <div className="grid min-w-0 gap-3 lg:grid-cols-2">
          <CodeBlock code={RUST} lang="rust" title="main.rs" />
          <CodeBlock code={PHP} lang="php" title="index.php" />
        </div>
        <figcaption className="font-mono text-[11px] text-muted-foreground">
          One user-agent parser, called from Rust and from PHP. In Appwrite the PHP call runs the Rust crate through the extension.
        </figcaption>
      </figure>

      <ol className="m-0 grid list-none border-t border-foreground p-0 sm:grid-cols-2 lg:grid-cols-4">
        {VALUES.map(({ title, text }, i) => (
          <li key={title} className="grid content-start gap-3 border-b border-border py-6 sm:pr-6 lg:border-b-0 lg:[&:not(:first-child)]:border-l lg:[&:not(:first-child)]:pl-6">
            <span className="font-mono text-[11px] text-highlight tabular-nums">{String(i + 1).padStart(2, '0')}</span>
            <h3 className="title m-0 text-[17px] leading-tight">{title}</h3>
            <p className="m-0 text-[13.5px] leading-relaxed text-muted-foreground">{text}</p>
          </li>
        ))}
      </ol>
    </section>
  )
}
