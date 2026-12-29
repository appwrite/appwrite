import { Table2 } from 'lucide-react'
import { useT } from '@/lib/i18n/translate'
import { CoverCard, InitDayCover } from './InitDayCover'

/** One query's answer: orders joined to customers, grouped by country. */
const ROWS = [
  ['Germany', '1,284', '$48.2k'],
  ['France', '973', '$35.9k'],
  ['Brazil', '811', '$22.4k'],
  ['Japan', '642', '$19.7k'],
] as const

/** Init 5's One more thing: a join and a group by, answered in one query. */
export function TablesDbDayVisual() {
  const t = useT()
  return (
    <InitDayCover headline="More from your tables">
      <CoverCard className="overflow-hidden">
        <div className="flex items-center gap-[0.6em] border-b border-white/8 px-[1em] py-[0.8em]">
          <Table2
            className="size-[1.3em] text-[var(--brand-cta)]"
            aria-hidden
          />
          <span className="font-medium text-white">orders</span>
          <span className="text-white/40">join</span>
          <span className="font-medium text-white">customers</span>
        </div>
        <div className="grid grid-cols-[1.4fr_1fr_1fr] gap-x-[1em] px-[1em] pb-[0.9em] pt-[0.8em]">
          {['Country', 'Orders', 'Revenue'].map((heading) => (
            <p key={heading} className="pb-[0.4em] text-[0.8em] text-white/50">
              {t(heading)}
            </p>
          ))}
          {ROWS.map(([country, orders, revenue]) => (
            <div key={country} className="contents">
              <p className="border-t border-white/8 py-[0.45em] text-white">
                {t(country)}
              </p>
              <p className="border-t border-white/8 py-[0.45em] tabular-nums text-white/85">
                {orders}
              </p>
              <p className="border-t border-white/8 py-[0.45em] tabular-nums text-white/85">
                {revenue}
              </p>
            </div>
          ))}
        </div>
      </CoverCard>
    </InitDayCover>
  )
}
