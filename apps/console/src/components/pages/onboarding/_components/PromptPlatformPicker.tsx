import { useRef } from 'react'
import { Check, ChevronDown, Ellipsis } from 'lucide-react'
import { FrameworkIcon } from '@/components/global/shared/FrameworkIcon'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useT } from '@/lib/i18n/translate'
import {
  ONBOARDING_OTHER_PROMPT_PLATFORM,
  ONBOARDING_PROMPT_PLATFORMS,
  type OnboardingPromptPlatform,
} from '@/lib/onboarding/connect'
import { cn } from '@/lib/utils'

/** A token in the prompt's flowing text, sized to sit on its line. */
const TOKEN_CLASS =
  'inline-flex h-[22px] items-center gap-1.5 rounded-md border border-border bg-muted/60 px-1.5 align-middle font-sans text-[12px] font-medium leading-none text-foreground transition-colors'

const GROUPS: { kind: OnboardingPromptPlatform['kind']; label: string }[] = [
  { kind: 'web', label: 'Web' },
  { kind: 'mobile', label: 'Mobile' },
]

/**
 * The framework in a first prompt, picked in place: a token in the prompt's
 * text that opens the platforms. "Other" turns it into a field to type one.
 */
export function PromptPlatformPicker({
  value,
  other,
  onChange,
  onOtherChange,
}: {
  /** A platform id, or `other`. */
  value: string
  /** The framework typed for "Other". */
  other: string
  onChange: (id: string) => void
  onOtherChange: (name: string) => void
}) {
  const t = useT()
  const inputRef = useRef<HTMLInputElement>(null)
  // Set when "Other" is picked, so the menu closing hands focus to its field.
  const focusFieldOnCloseRef = useRef(false)
  const isOther = value === ONBOARDING_OTHER_PROMPT_PLATFORM.id
  const platform = ONBOARDING_PROMPT_PLATFORMS.find((item) => item.id === value)
  const placeholder = t('Your framework')

  return (
    <DropdownMenu>
      {isOther ? (
        <span
          className={cn(
            TOKEN_CLASS,
            'gap-1 pe-0.5 focus-within:border-ring focus-within:ring-1 focus-within:ring-ring/40',
          )}
        >
          {/* The hidden copy sizes the field to its text. */}
          <span className="inline-grid">
            <span
              aria-hidden
              className="invisible col-start-1 row-start-1 whitespace-pre"
            >
              {other || placeholder}
            </span>
            <input
              ref={inputRef}
              value={other}
              onChange={(event) => onOtherChange(event.target.value)}
              placeholder={placeholder}
              aria-label={placeholder}
              maxLength={40}
              // Its own width would win over the text's; the copy above sets it.
              size={1}
              spellCheck={false}
              autoComplete="off"
              className="col-start-1 row-start-1 w-full min-w-0 bg-transparent outline-none placeholder:font-normal placeholder:text-muted-foreground"
            />
          </span>
          <DropdownMenuTrigger asChild>
            <button
              type="button"
              aria-label={t('Platform')}
              className="inline-flex h-[18px] w-[18px] cursor-pointer items-center justify-center rounded-sm text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/50 data-[state=open]:bg-muted"
            >
              <ChevronDown className="h-3 w-3" />
            </button>
          </DropdownMenuTrigger>
        </span>
      ) : (
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            aria-label={`${t('Platform')}: ${platform?.label ?? ''}`}
            className={cn(
              TOKEN_CLASS,
              'cursor-pointer outline-none hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 data-[state=open]:bg-muted',
            )}
          >
            <FrameworkIcon
              framework={platform?.icon}
              size="sm"
              className="h-3.5 w-3.5"
            />
            {platform?.label}
            <ChevronDown className="h-3 w-3 text-muted-foreground" />
          </button>
        </DropdownMenuTrigger>
      )}
      <DropdownMenuContent
        align="start"
        sideOffset={6}
        className="w-56"
        // Picking "Other" hands focus to its field, not back to the menu
        // button. Any other close (a click elsewhere, Escape) keeps the
        // default, which leaves focus where that click put it.
        onCloseAutoFocus={(event) => {
          if (!focusFieldOnCloseRef.current) return
          focusFieldOnCloseRef.current = false
          event.preventDefault()
          inputRef.current?.focus()
        }}
      >
        {GROUPS.map((group, index) => (
          <div key={group.kind}>
            {index > 0 ? <DropdownMenuSeparator /> : null}
            <DropdownMenuLabel className="text-[12px] font-normal text-muted-foreground">
              {t(group.label)}
            </DropdownMenuLabel>
            {ONBOARDING_PROMPT_PLATFORMS.filter(
              (item) => item.kind === group.kind,
            ).map((item) => (
              <DropdownMenuItem
                key={item.id}
                onSelect={() => onChange(item.id)}
                className="text-[13px]"
              >
                {/* The name says it; the logo is decoration. */}
                <span aria-hidden className="inline-flex">
                  <FrameworkIcon
                    framework={item.icon}
                    size="sm"
                    className="h-4 w-4"
                  />
                </span>
                <span>{item.label}</span>
                {item.hint ? (
                  <span className="text-[12px] text-muted-foreground">
                    {item.hint}
                  </span>
                ) : null}
                {item.id === value ? (
                  <Check className="ms-auto h-3.5 w-3.5" />
                ) : null}
              </DropdownMenuItem>
            ))}
          </div>
        ))}
        <DropdownMenuSeparator />
        <DropdownMenuItem
          onSelect={() => {
            focusFieldOnCloseRef.current = true
            onChange(ONBOARDING_OTHER_PROMPT_PLATFORM.id)
          }}
          className="text-[13px]"
        >
          <Ellipsis className="h-4 w-4 text-muted-foreground" />
          <span>{t('Other')}</span>
          {isOther ? <Check className="ms-auto h-3.5 w-3.5" /> : null}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
