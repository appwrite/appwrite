import type {
  InitDisplayEvent,
  LaunchEventScheduleItem,
} from '@/lib/init/types'
import {
  buildGoogleCalendarScheduleItemEventUrl,
  downloadInitScheduleItemCalendar,
  openGoogleCalendarEventUrl,
} from '@/lib/init/init-calendar'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useT } from '@/lib/i18n/translate'
import { CalendarPlus, Download } from 'lucide-react'

export function InitScheduleCalendarButton({
  event,
  item,
}: {
  event: InitDisplayEvent
  item: LaunchEventScheduleItem
}) {
  const t = useT()
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="flex shrink-0 cursor-pointer items-center text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
          aria-label={t('Add {title} to calendar').replace('{title}', t(item.title))}
        >
          <CalendarPlus className="size-3.5" aria-hidden />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-[220px]">
        <DropdownMenuItem
          onClick={() =>
            openGoogleCalendarEventUrl(
              buildGoogleCalendarScheduleItemEventUrl(event, item),
            )
          }
        >
          Google Calendar
        </DropdownMenuItem>
        <DropdownMenuItem
          onClick={() => downloadInitScheduleItemCalendar(event, item)}
        >
          Apple & Outlook (.ics)
          <Download className="ms-auto size-4" />
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
