import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import type { ReviewedDnsRecord } from '@/lib/domains/delegation'
import { useT } from '@/lib/i18n/translate'

const HEAD =
  'px-4 py-3 text-[12px] font-semibold text-muted-foreground uppercase tracking-wider'

/** The copied records that point at what the previous DNS provider hosts. */
export function ReviewRecords({
  records,
  onUpdate,
}: {
  records: ReviewedDnsRecord[]
  onUpdate: (record: ReviewedDnsRecord) => void
}) {
  const t = useT()

  return (
    <div className="mb-4 rounded-xl border border-amber-500/30 bg-card/50 overflow-hidden">
      <div className="px-6 py-4">
        <h3 className="text-[15px] font-semibold text-foreground">
          {t('Records to update')}
        </h3>
        <p className="text-[13px] text-muted-foreground mt-2">
          {t(
            "These point to your DNS provider's own services, not to your server. Enter your server's address, or delete the ones you don't need.",
          )}
        </p>
      </div>
      <div className="border-t border-border" />
      <div className="max-h-[min(40dvh,320px)] overflow-y-auto">
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent border-b border-border">
              <TableHead className={HEAD}>{t('Name')}</TableHead>
              <TableHead className={HEAD}>{t('Type')}</TableHead>
              <TableHead className={HEAD}>{t('Value')}</TableHead>
              <TableHead className={`${HEAD} text-end w-[100px]`} />
            </TableRow>
          </TableHeader>
          <TableBody>
            {records.map((record) => (
              <TableRow key={record.$id}>
                <TableCell className="px-4 py-3 font-mono text-[12px]">
                  {record.name || '@'}
                </TableCell>
                <TableCell className="px-4 py-3 text-[12px]">
                  {record.type}
                </TableCell>
                <TableCell className="px-4 py-3 font-mono text-[12px] break-all">
                  {record.value}
                </TableCell>
                <TableCell className="px-4 py-3 text-end">
                  <Button
                    size="sm"
                    className="h-7 px-2.5 text-[12px]"
                    variant="outline"
                    onClick={() => onUpdate(record)}
                  >
                    {t('Update')}
                  </Button>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>
    </div>
  )
}
