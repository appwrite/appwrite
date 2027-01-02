import { useEffect, useState } from 'react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import {
  useInsertMongoDocuments,
  useReplaceMongoDocument,
} from '@/lib/react-query/hooks'
import {
  ejsonEquals,
  formatShell,
  isBsonWrapper,
  isEJsonObject,
  newObjectId,
  parseShell,
  parseShellDocument,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { MongoCodeEditor } from './MongoCodeEditor'

export type MongoDocumentEditorState =
  | { mode: 'insert'; documents?: EJsonObject[] }
  | { mode: 'update'; document: EJsonObject }

/** Puts `_id` first and gives a document without one a new ObjectId. */
export function withObjectId(document: EJsonObject): EJsonObject {
  if ('_id' in document) {
    const { _id, ...rest } = document
    return { _id, ...rest }
  }
  return { _id: newObjectId(), ...document }
}

function initialText(state: MongoDocumentEditorState): string {
  if (state.mode === 'update') return formatShell(state.document)
  const documents = state.documents?.length ? state.documents : [{}]
  const prepared = documents.map(withObjectId)
  return formatShell(prepared.length === 1 ? prepared[0] : prepared)
}

/** One document, or an array of documents to insert together. */
function parseInsertText(
  text: string,
  t: (text: string) => string,
): EJsonObject[] {
  const value = parseShell(text)
  const items = Array.isArray(value) ? value : [value]
  if (items.length === 0) throw new Error(t('Add at least one document.'))
  return items.map((item, index) => {
    if (!isEJsonObject(item) || isBsonWrapper(item)) {
      throw new Error(
        Array.isArray(value)
          ? t('Item {index} is not a document.').replace(
              '{index}',
              String(index + 1),
            )
          : t('Enter a document or an array of documents.'),
      )
    }
    return item
  })
}

export function MongoDocumentEditorDialog({
  open,
  onOpenChange,
  projectId,
  databaseId,
  collection,
  state,
  fields,
  updateDisabledReason,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
  collection: string
  state: MongoDocumentEditorState
  fields?: string[]
  /** Why the document cannot be replaced, such as in a time series collection. */
  updateDisabledReason?: string
}) {
  const t = useT()
  const [text, setText] = useState(() => initialText(state))
  const insertDocuments = useInsertMongoDocuments(
    projectId,
    databaseId,
    collection,
  )
  const replaceDocument = useReplaceMongoDocument(
    projectId,
    databaseId,
    collection,
  )
  const pending = insertDocuments.isPending || replaceDocument.isPending
  const submitDisabledReason =
    state.mode === 'update' ? updateDisabledReason : undefined

  useEffect(() => {
    if (open) setText(initialText(state))
  }, [open, state])

  const handleSubmit = async () => {
    if (pending || submitDisabledReason) return
    try {
      if (state.mode === 'insert') {
        const documents = parseInsertText(text, t).map(withObjectId)
        await insertDocuments.mutateAsync(documents)
        toast.success(
          documents.length === 1
            ? t('Document inserted')
            : t('{count} documents inserted').replace(
                '{count}',
                documents.length.toLocaleString(getIntlLocale()),
              ),
        )
      } else {
        const document = parseShellDocument(text)
        const id = state.document._id
        if ('_id' in document && !ejsonEquals(document._id, id)) {
          toast.error(
            t(
              'The _id field cannot change. Insert a copy with the new _id instead.',
            ),
          )
          return
        }
        await replaceDocument.mutateAsync({ id, document })
        toast.success(t('Document updated'))
      }
      onOpenChange(false)
    } catch (error) {
      toast.error(
        getErrorMessage(
          error,
          state.mode === 'insert'
            ? t('Failed to insert documents')
            : t('Failed to update document'),
        ),
      )
    }
  }

  const title =
    state.mode === 'insert' ? t('Insert documents') : t('Update document')
  const description =
    state.mode === 'insert'
      ? t(
          'Enter one document, or an array of documents to insert together. Documents without an _id get a new ObjectId.',
        )
      : t(
          'The document is replaced with what you save here. Fields you remove are deleted.',
        )

  return (
    <Dialog open={open} onOpenChange={(next) => !pending && onOpenChange(next)}>
      <DialogContent className="p-0 sm:max-w-3xl">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {description}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="px-6 pt-4 pb-4">
          <MongoCodeEditor
            value={text}
            onChange={setText}
            validate={(value) => {
              if (state.mode === 'insert') parseShell(value)
              else parseShellDocument(value)
            }}
            fields={fields}
            onSubmit={() => void handleSubmit()}
            height={420}
            ariaLabel={title}
            readOnly={pending}
          />
          <p className="mt-2 text-[12px] text-muted-foreground">
            {t(
              'mongosh syntax and Extended JSON both work, for example ObjectId(), ISODate() and NumberDecimal().',
            )}
          </p>
        </div>
        <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={pending}
          >
            {t('Cancel')}
          </Button>
          <Tooltip>
            <TooltipTrigger asChild>
              <span className="inline-flex">
                <Button
                  type="button"
                  className="w-full sm:w-auto"
                  onClick={() => void handleSubmit()}
                  disabled={pending || Boolean(submitDisabledReason)}
                >
                  {state.mode === 'insert' ? t('Insert') : t('Update')}
                </Button>
              </span>
            </TooltipTrigger>
            {submitDisabledReason ? (
              <TooltipContent side="top" className="max-w-xs text-xs">
                {submitDisabledReason}
              </TooltipContent>
            ) : null}
          </Tooltip>
        </div>
      </DialogContent>
    </Dialog>
  )
}
