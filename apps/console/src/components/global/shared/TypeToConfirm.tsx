import { useT } from '@/lib/i18n/translate'

/** "Type my-project to confirm", with the value to type set as code. */
export function TypeToConfirm({ value }: { value: string | undefined }) {
  const t = useT()
  const [before, after = ''] = t('Type {name} to confirm').split('{name}')

  return (
    <>
      {before}
      <span className="rounded bg-muted px-1.5 py-0.5 font-mono font-medium text-foreground">
        {value}
      </span>
      {after}
    </>
  )
}
