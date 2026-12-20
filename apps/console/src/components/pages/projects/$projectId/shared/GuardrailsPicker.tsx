import { useMemo } from 'react'
import { Link } from '@tanstack/react-router'
import {
  DndContext,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
  type DragEndEvent,
} from '@dnd-kit/core'
import {
  SortableContext,
  arrayMove,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from '@dnd-kit/sortable'
import type { Models } from '@appwrite.io/console'
import { GripVertical, X } from 'lucide-react'
import { SearchableSelect } from '@/components/global/shared/SearchableSelect'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  AI_MAX_GUARDRAILS_PER_RESOURCE,
  getAIGuardrailType,
} from '@/lib/ai/guardrails'
import {
  getAxisRestrictedDragModifiers,
  sortableAxisTransform,
} from '@/lib/dnd-modifiers'
import { useT } from '@/lib/i18n/translate'
import { useAIGuardrails } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { cn } from '@/lib/utils'
import {
  GuardrailActionBadge,
  GuardrailType,
} from '../ai/_components/GuardrailCells'
import { useAIAccess } from '../ai/_components/use-ai-access'
import { useProjectSupportsAI } from './AIPlanGate'

const dragModifiers = getAxisRestrictedDragModifiers('vertical')

const ICON_BUTTON_CLASS =
  'flex h-8 w-8 shrink-0 items-center justify-center rounded-md text-muted-foreground outline-none transition-colors hover:bg-muted hover:text-foreground focus-visible:bg-muted focus-visible:text-foreground disabled:pointer-events-none disabled:opacity-50'

/**
 * Whether an API key, a function or a site of the project can be given
 * guardrails here: the AI product is on, the plan has it, and the member may
 * read guardrails.
 */
export function useGuardrailsAvailable(projectId: string | null | undefined) {
  const { features } = useConsoleProfile()
  const aiProjectId = features.ai ? projectId : null
  const { supportsAI } = useProjectSupportsAI(aiProjectId)
  const { canSeeGuardrails } = useAIAccess(aiProjectId)
  return !!aiProjectId && supportsAI && canSeeGuardrails
}

interface GuardrailsPickerProps {
  projectId: string
  /** The `guardrailIds` param: guardrails run in this order. */
  value: string[]
  onChange: (guardrailIds: string[]) => void
  disabled?: boolean
}

/** Picks guardrails of the project for an API key, a function or a site, and orders them. */
export function GuardrailsPicker({
  projectId,
  value,
  onChange,
  disabled = false,
}: GuardrailsPickerProps) {
  const t = useT()
  const { guardrails, isLoading, error } = useAIGuardrails(projectId)
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 6 } }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  )
  const atLimit = value.length >= AI_MAX_GUARDRAILS_PER_RESOURCE

  const items = useMemo(
    () =>
      guardrails
        .filter((guardrail) => !value.includes(guardrail.$id))
        .map((guardrail) => {
          const type = getAIGuardrailType(guardrail.type)
          return {
            value: guardrail.$id,
            label: guardrail.name,
            searchText: `${guardrail.name} ${guardrail.$id}`,
            description: t(type?.label ?? guardrail.type),
            icon: type?.icon,
            badge: <GuardrailActionBadge action={guardrail.action} />,
          }
        }),
    [guardrails, value, t],
  )

  const handleDragEnd = ({ active, over }: DragEndEvent) => {
    if (!over || active.id === over.id) return
    onChange(
      arrayMove(
        value,
        value.indexOf(String(active.id)),
        value.indexOf(String(over.id)),
      ),
    )
  }

  if (isLoading) {
    return (
      <p className="text-[13px] text-muted-foreground">
        {t('Loading guardrails...')}
      </p>
    )
  }

  if (error && guardrails.length === 0) {
    return (
      <p className="text-[13px] text-destructive">
        {getErrorMessage(error, t('Failed to load guardrails'))}
      </p>
    )
  }

  if (guardrails.length === 0 && value.length === 0) {
    return (
      <p className="text-[13px] text-muted-foreground">
        {t('This project has no guardrails yet.')}{' '}
        <Link
          to="/projects/$projectId/ai/guardrails"
          params={{ projectId }}
          className="link-neutral"
        >
          {t('Create guardrail')}
        </Link>
      </p>
    )
  }

  return (
    <div className="space-y-3">
      {value.length > 0 ? (
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          modifiers={dragModifiers}
          onDragEnd={handleDragEnd}
        >
          <SortableContext items={value} strategy={verticalListSortingStrategy}>
            <ul className="divide-y divide-border overflow-hidden rounded-lg border border-border bg-card">
              {value.map((guardrailId) => (
                <PickedGuardrail
                  key={guardrailId}
                  projectId={projectId}
                  guardrailId={guardrailId}
                  guardrail={guardrails.find(
                    (guardrail) => guardrail.$id === guardrailId,
                  )}
                  disabled={disabled}
                  onRemove={() =>
                    onChange(value.filter((id) => id !== guardrailId))
                  }
                />
              ))}
            </ul>
          </SortableContext>
        </DndContext>
      ) : null}

      {/* The select lays out nothing of its own, so it takes no spacing. */}
      <div>
        <SearchableSelect
          value=""
          onValueChange={(guardrailId) => {
            if (!guardrailId || value.includes(guardrailId) || atLimit) return
            onChange([...value, guardrailId])
          }}
          items={items}
          ariaLabel={t('Add guardrail')}
          placeholder={t('Add guardrail')}
          searchPlaceholder={t('Search guardrails...')}
          emptyMessage={
            items.length === 0
              ? t('Every guardrail is already added')
              : t('No guardrails match this search')
          }
          listClassName="min-h-0"
          disabled={disabled || atLimit}
        />
      </div>

      <p className="text-[12px] text-muted-foreground">
        {value.length > 1 ? (
          <>
            {t(
              'They run from top to bottom, and the first that blocks ends the request.',
            )}{' '}
            {atLimit
              ? `${t('You can add at most {count}.').replace(
                  '{count}',
                  String(AI_MAX_GUARDRAILS_PER_RESOURCE),
                )} `
              : null}
          </>
        ) : null}
        <Link
          to="/projects/$projectId/ai/guardrails"
          params={{ projectId }}
          className="link-neutral whitespace-nowrap"
        >
          {t('Manage guardrails')}
        </Link>
      </p>
    </div>
  )
}

function PickedGuardrail({
  projectId,
  guardrailId,
  guardrail,
  disabled,
  onRemove,
}: {
  projectId: string
  guardrailId: string
  /** Missing while the list doesn't have it, as right after it was created elsewhere. */
  guardrail: Models.AiGuardrail | undefined
  disabled: boolean
  onRemove: () => void
}) {
  const t = useT()
  const {
    attributes,
    listeners,
    setNodeRef,
    setActivatorNodeRef,
    transform,
    isDragging,
  } = useSortable({ id: guardrailId, disabled, transition: null })
  const name = guardrail?.name ?? guardrailId

  return (
    <li
      ref={setNodeRef}
      style={{ transform: sortableAxisTransform(transform, 'vertical') }}
      className={cn(
        'flex min-h-10 items-center gap-1 bg-card px-1.5 py-1',
        isDragging && 'relative z-10 bg-muted',
      )}
    >
      <button
        ref={setActivatorNodeRef}
        type="button"
        className={cn(
          ICON_BUTTON_CLASS,
          'cursor-grab touch-none active:cursor-grabbing',
        )}
        {...attributes}
        {...listeners}
        disabled={disabled}
        aria-label={`${t('Drag to reorder')} ${name}`}
      >
        <GripVertical className="h-4 w-4" />
      </button>
      <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-foreground">
        {guardrail ? (
          <Link
            to="/projects/$projectId/ai/guardrails"
            params={{ projectId }}
            search={{ guardrailId }}
            className="link-neutral"
          >
            {name}
          </Link>
        ) : (
          name
        )}
      </span>
      {guardrail ? (
        <span className="flex shrink-0 items-center gap-3 px-2">
          <GuardrailType type={guardrail.type} />
          <GuardrailActionBadge action={guardrail.action} />
        </span>
      ) : null}
      <button
        type="button"
        className={ICON_BUTTON_CLASS}
        onClick={onRemove}
        disabled={disabled}
        aria-label={`${t('Remove')} ${name}`}
      >
        <X className="h-4 w-4" />
      </button>
    </li>
  )
}
