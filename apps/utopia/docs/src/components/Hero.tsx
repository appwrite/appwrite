import { Link } from '@tanstack/react-router'
import { ArrowRight, ArrowUpRight } from 'lucide-react'
import type { ReactNode } from 'react'
import { Circuit } from './Circuit'
import { CodeBlock, CopyButton } from './Code'
import { Factory, type Plan } from './Factory'
import { shortLines } from './Size'
import { Time } from './Time'
import { crates, formatCount, type Index } from '@/lib/docs'
import { useDebug } from '@/lib/prefs'
import { epoch } from '@/lib/time'

// The user-agent guide's first example, compiled and run in CI.
const RUST = `use utopia_user_agent::UserAgent;

let agent = UserAgent::parse(
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.6478.127 Safari/537.36",
);
let client = agent.client();

assert!(client.is_browser());
assert_eq!(client.name.as_deref(), Some(&b"Chrome"[..]));
assert_eq!(client.version.as_deref(), Some(&b"126.0"[..]));`

/** What the libraries give you, each a claim the site and the repository back up. */
const VALUES = [
  {
    title: 'One problem per crate',
    text: 'Depend on a DSN parser without pulling in an image library. Each crate is small and documents its own API.',
  },
  {
    title: 'Released on its own',
    text: 'Each crate is versioned and published to crates.io on its own, with its reference here and on docs.rs.',
  },
  {
    title: 'Examples that run',
    text: 'Every guide example is a complete program, compiled and run in CI, so what you copy works.',
  },
  {
    title: 'Running in Appwrite',
    text: 'Appwrite, the open-source cloud platform, runs these crates under its full test suite.',
  },
]

/** One figure of the hero's plate: a numbered label, the figure and its words, a small drawing of it, and a line on what it counts. */
function Metric({ n, label, search, figure, words, drawing, note }: { n: number; label: string; search?: Record<string, string>; figure: ReactNode; words: ReactNode; drawing: ReactNode; note: ReactNode }) {
  return (
    <Link to="/libraries" search={search} className="group relative grid min-w-0 grid-rows-[auto_auto_44px_auto] content-start gap-4 px-6 pt-5 pb-6 text-left transition-colors hover:bg-card">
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

/** Two labels under a drawing, at its ends. */
function Ends({ left, right }: { left: ReactNode; right: ReactNode }) {
  return (
    <span className="flex justify-between font-mono text-[9.5px] text-muted-foreground tabular-nums">
      <span>{left}</span>
      <span>{right}</span>
    </span>
  )
}

/**
 * The hero's plate of figures, each drawn as well as counted: the crates (one square each), their public API
 * (the share documented), their examples (one bar per crate) and their source (code against comments).
 */
function Metrics({ index }: { index: Index }) {
  const published = crates(index.libraries, useDebug())
  const categories = new Set(published.map((l) => l.category)).size
  const items = published.reduce((n, l) => n + l.counts.items, 0) || 1
  const documented = published.reduce((n, l) => n + l.counts.documented, 0)
  const share = documented / items
  const examples = published.reduce((n, l) => n + l.counts.examples, 0)
  const perCrate = published.map((l) => ({ slug: l.slug, title: l.title, examples: l.counts.examples })).sort((a, b) => b.examples - a.examples)
  const most = perCrate[0]?.examples || 1
  const guides = published.filter((l) => l.counts.guide).length
  // The shown crates' lines, so the figure counts what the squares do (the debug-only crates too while debug is open).
  const lines = published.reduce(
    (t, l) => (l.size.rust ? { total: t.total + l.size.rust.total, code: t.code + l.size.rust.code, comments: t.comments + l.size.rust.comments, blank: t.blank + l.size.rust.blank } : t),
    { total: 0, code: 0, comments: 0, blank: 0 },
  )
  return (
    <div className="relative mx-auto grid w-full max-w-[1100px] border-y border-foreground bg-background sm:grid-cols-2 lg:grid-cols-4 [&>*]:border-border max-sm:[&>*+*]:border-t sm:max-lg:[&>*:nth-child(n+3)]:border-t sm:[&>*:nth-child(even)]:border-l lg:[&>*+*]:border-l">
      <Metric
        n={1}
        label="Crates"
        figure={published.length}
        words={
          <>
            crates
            <br />
            on crates.io
          </>
        }
        drawing={
          <span className="grid max-w-[260px] grid-cols-[repeat(18,minmax(0,1fr))] gap-[3px]" role="img" aria-label={`${published.length} crates`}>
            {published.map((l) => (
              <span key={l.slug} className={`aspect-square ${l.debug ? 'bg-debug' : 'bg-rust'}`} title={l.rust?.name ?? l.title} />
            ))}
          </span>
        }
        note={<>In {categories} categories, from HTTP servers and queues to databases, authentication and storage.</>}
      />
      <Metric
        n={2}
        label="API"
        search={{ sort: 'size' }}
        figure={formatCount(items)}
        words={
          <>
            public
            <br />
            APIs
          </>
        }
        drawing={
          <span className="grid gap-1.5" role="img" aria-label={`${Math.floor(share * 100)}% of ${formatCount(items)} public APIs documented`}>
            <span className="flex h-[7px] bg-muted">
              <span className="block h-full bg-ink-soft" style={{ width: `${share * 100}%` }} />
            </span>
            <Ends left={`${Math.floor(share * 100)}% documented`} right="docs.rs" />
          </span>
        }
        note={<>Each crate's reference is on this site and on docs.rs, written in its doc comments.</>}
      />
      <Metric
        n={3}
        label="Examples"
        search={{ sort: 'examples' }}
        figure={formatCount(examples)}
        words={
          <>
            examples
            <br />
            in the docs
          </>
        }
        drawing={
          <span className="grid gap-1.5" role="img" aria-label={`Examples per crate, up to ${most}`}>
            <span className="flex h-[26px] items-end gap-px">
              {perCrate.map((c) => (
                <span key={c.slug} className="block flex-1 bg-ink-soft" style={{ height: `${Math.max(6, (c.examples / most) * 100)}%` }} title={`${c.title}: ${c.examples}`} />
              ))}
            </span>
            <Ends left="per crate" right={`up to ${most}`} />
          </span>
        }
        note={<>{guides} crates have a getting-started guide, and every example is a complete program tested in CI.</>}
      />
      <Metric
        n={4}
        label="Open source"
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
            <Ends left={`${shortLines(lines.code)} code`} right={`${shortLines(lines.comments)} docs`} />
          </span>
        }
        note={<>All of it in the open on GitHub, built and maintained by the Appwrite team.</>}
      />
    </div>
  )
}

/** The home page's opening: the latest release, the claim and how to start, the figures, Appwrite drawn as the board the crates build, an example, and what the libraries give you. */
export function Hero({ index, factory }: { index: Index; factory: Plan | null }) {
  const start = index.libraries.find((l) => l.slug === 'user-agent' && l.rust)
  const install = `cargo add ${start?.rust?.name ?? 'utopia-user-agent'}`
  const latest = crates(index.libraries, useDebug()).sort((a, b) => epoch(b.released) - epoch(a.released))[0]
  return (
    <section className="grid grid-cols-[minmax(0,1fr)] gap-20 pt-10 pb-4 sm:pt-16">
      {/* The opening: one centred column (news, claim, pitch, actions, install), the figures, and the board on the same axis below. */}
      <div className="relative grid min-w-0 grid-cols-[minmax(0,1fr)] gap-16">
        <Circuit className="pointer-events-none absolute inset-x-0 top-40 h-[340px] w-full" />
        <div className="relative mx-auto grid w-full max-w-[1000px] min-w-0 grid-cols-[minmax(0,1fr)] justify-items-center gap-7 text-center">
          {latest?.rust && latest.released ? (
            <Link
              to="/$lib"
              params={{ lib: latest.slug }}
              className="group inline-flex h-8 max-w-full items-center gap-2.5 border border-border bg-background/80 pr-2.5 pl-3 font-mono text-[11px] tracking-[0.08em] text-ink-soft uppercase backdrop-blur transition-colors hover:border-ring hover:text-foreground"
            >
              <span className="marker" aria-hidden />
              <span className="truncate">Latest release</span>
              <span className="h-3.5 w-px bg-border" aria-hidden />
              <span className="truncate text-foreground normal-case">
                {latest.rust.name} {latest.rust.version}
              </span>
              <Time date={latest.released} className="hidden whitespace-nowrap sm:inline" />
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
        <CodeBlock code={RUST} lang="rust" title="main.rs" />
        <figcaption className="font-mono text-[11px] text-muted-foreground">
          Parse a user agent with {start?.rust?.name ?? 'utopia-user-agent'}: the first example of its guide, compiled and run in CI.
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
