import { useEffect } from 'react'
import {
  type AnalyticsEventName,
  type AnalyticsProps,
  HISTORY_ACTION,
  UNTAGGED_ACTION,
  getSafeInternalPathParts,
  rememberAnalyticsAction,
} from '@/lib/analytics'
import { getAnalyticsActionEventName } from '@/lib/analytics-actions'
import { deferAfterPaint } from '@/lib/defer-after-paint'
import { useAnalytics } from './use-analytics'

const CLICK_SELECTOR = [
  'a[href]',
  'button',
  'input[type="button"]',
  'input[type="submit"]',
  'input[type="reset"]',
  '[role="button"]',
  '[role="menuitem"]',
  '[role="option"]',
  '[role="radio"]',
  '[role="tab"]',
  '[role="switch"]',
  '[role="checkbox"]',
].join(',')

const CHANGE_SELECTOR = [
  'select',
  'input[type="checkbox"]',
  'input[type="radio"]',
  'input[type="range"]',
  '[role="switch"]',
  '[role="checkbox"]',
].join(',')

/** Buttons that open a menu, such as a Radix `DropdownMenuTrigger`. */
const MENU_TRIGGER_SELECTOR = '[aria-haspopup="menu"]'

const DIALOG_SELECTOR = '[role="dialog"], [role="alertdialog"]'
const DIALOG_ATTR_FILTER = ['aria-hidden', 'data-state', 'inert']

function isHTMLElement(value: EventTarget | null): value is HTMLElement {
  return value instanceof HTMLElement
}

function isFormElement(value: EventTarget | null): value is HTMLFormElement {
  return value instanceof HTMLFormElement
}

function shouldSkipAnalytics(element: Element) {
  return Boolean(
    element.closest(
      '[data-analytics-track="manual"], [data-analytics-track="false"]',
    ),
  )
}

function getElementRole(element: HTMLElement) {
  const explicitRole = element.getAttribute('role')
  if (explicitRole) return explicitRole
  if (element instanceof HTMLAnchorElement) return 'link'
  if (element instanceof HTMLButtonElement) return 'button'
  if (element instanceof HTMLInputElement) return element.type || 'input'
  if (element instanceof HTMLSelectElement) return 'select'
  return element.tagName.toLowerCase()
}

function getBaseClickEventName(element: HTMLElement): AnalyticsEventName {
  const role = getElementRole(element)
  if (role === 'tab') return 'Tab Changed'
  if (role === 'menuitem') return 'Menu Item Clicked'
  if (role === 'option') return 'Control Changed'
  if (role === 'switch' || role === 'checkbox' || role === 'radio') {
    return 'Control Changed'
  }
  if (element instanceof HTMLAnchorElement) {
    try {
      const url = new URL(element.href)
      return url.origin === window.location.origin
        ? 'Navigation Clicked'
        : 'External Link Opened'
    } catch {
      return 'Navigation Clicked'
    }
  }
  return 'Button Clicked'
}

/**
 * Prefer curated `data-analytics` actions (see `ANALYTICS_ACTIONS`).
 * Never derive names from visible text, aria-labels, or tooltips: those often
 * include resource names and create unbounded Plausible cardinality.
 */
function getDynamicEvent(
  element: HTMLElement,
  fallback: AnalyticsEventName,
): { eventName: string; props: AnalyticsProps } {
  const actionHost = element.closest<HTMLElement>('[data-analytics]')
  const actionId = actionHost?.getAttribute('data-analytics')
  if (actionId) {
    const catalogName = getAnalyticsActionEventName(actionId)
    // `action` carries the catalog id so reports can group clicks by button
    // in one query (Plausible can't group by event name without goals).
    if (catalogName) {
      return { eventName: catalogName, props: { action: actionId } }
    }
  }

  return { eventName: fallback, props: {} }
}

function getLinkProps(element: HTMLAnchorElement): AnalyticsProps {
  try {
    const url = new URL(element.href)
    const isExternal = url.origin !== window.location.origin
    if (isExternal) {
      return {
        external: true,
        has_query: url.search.length > 0,
        has_hash: url.hash.length > 0,
      }
    }

    const { scope, area } = getSafeInternalPathParts(url.pathname)
    return {
      external: false,
      destination_scope: scope,
      destination_area: area,
      has_query: url.search.length > 0,
      has_hash: url.hash.length > 0,
    }
  } catch {
    return { external: false }
  }
}

function getClickProps(
  element: HTMLElement,
  event: MouseEvent | KeyboardEvent,
): AnalyticsProps {
  const role = getElementRole(element)
  const props: AnalyticsProps = {
    element: role,
    modifier_key:
      event.metaKey || event.ctrlKey || event.shiftKey || event.altKey,
  }

  if (element instanceof HTMLAnchorElement) {
    return { ...props, ...getLinkProps(element) }
  }

  if (element instanceof HTMLButtonElement) {
    props.button_type = element.type || 'button'
  }

  if (element instanceof HTMLInputElement) {
    props.control_type = element.type || 'input'
  }

  return props
}

function getChangeProps(element: HTMLElement): AnalyticsProps {
  const role = getElementRole(element)
  const props: AnalyticsProps = {
    element: role,
  }

  if (element instanceof HTMLInputElement) {
    props.control_type = element.type || 'input'
    props.checked =
      element.type === 'checkbox' || element.type === 'radio'
        ? element.checked
        : undefined
    props.has_value = element.value.length > 0
  }

  if (element instanceof HTMLSelectElement) {
    props.control_type = element.multiple ? 'multi_select' : 'select'
    props.has_value = element.value.length > 0
  }

  return props
}

function getFormProps(): AnalyticsProps {
  return {}
}

function getDialogElements(element: Element) {
  const dialogs: HTMLElement[] = []
  if (
    element instanceof HTMLElement &&
    element.matches(DIALOG_SELECTOR)
  ) {
    dialogs.push(element)
  }
  dialogs.push(
    ...Array.from(
      element.querySelectorAll<HTMLElement>(DIALOG_SELECTOR),
    ),
  )
  return dialogs
}

function isDialogOpen(element: HTMLElement) {
  return (
    !element.hasAttribute('inert') &&
    element.getAttribute('aria-hidden') !== 'true' &&
    element.dataset.state !== 'closed'
  )
}

function getDialogProps(element: HTMLElement): AnalyticsProps {
  return {
    role: element.getAttribute('role') ?? 'dialog',
  }
}

export function useGlobalAnalyticsTracker() {
  const { track } = useAnalytics()

  // Back and forward open pages without a click. The router renders the page
  // it goes to within this same event, so this listens in the capture phase,
  // before the router, and stays attached across route changes.
  useEffect(() => {
    const handlePopState = () => {
      rememberAnalyticsAction(HISTORY_ACTION)
    }
    window.addEventListener('popstate', handlePopState, true)
    return () => window.removeEventListener('popstate', handlePopState, true)
  }, [])

  useEffect(() => {
    const activeDialogs = new Set<HTMLElement>()
    const dialogObservers = new Map<HTMLElement, MutationObserver>()

    const trackDeferred = (
      eventName: AnalyticsEventName,
      props: AnalyticsProps = {},
    ) => {
      deferAfterPaint(() => {
        track(eventName, props)
      })
    }

    const syncDialog = (dialog: HTMLElement) => {
      const isOpen = isDialogOpen(dialog)
      const isActive = activeDialogs.has(dialog)

      if (isOpen && !isActive) {
        activeDialogs.add(dialog)
        trackDeferred('Dialog Opened', getDialogProps(dialog))
      } else if (!isOpen && isActive) {
        activeDialogs.delete(dialog)
        trackDeferred('Dialog Closed', getDialogProps(dialog))
      }
    }

    const observeDialog = (dialog: HTMLElement) => {
      if (dialogObservers.has(dialog)) return

      const dialogObserver = new MutationObserver(() => {
        syncDialog(dialog)
      })

      dialogObserver.observe(dialog, {
        attributes: true,
        attributeFilter: DIALOG_ATTR_FILTER,
      })

      dialogObservers.set(dialog, dialogObserver)
      syncDialog(dialog)
    }

    const unobserveDialog = (dialog: HTMLElement) => {
      const dialogObserver = dialogObservers.get(dialog)
      if (!dialogObserver) return
      dialogObserver.disconnect()
      dialogObservers.delete(dialog)
    }

    const handleClick = (event: MouseEvent) => {
      // A click on an icon targets the SVG inside the control: it counts too.
      if (!(event.target instanceof Element)) return
      const element = event.target.closest(CLICK_SELECTOR)
      if (!(element instanceof HTMLElement)) return
      // Counted when pressed instead (see handlePointerDown).
      if (element.matches(MENU_TRIGGER_SELECTOR)) return
      trackPress(element, event)
    }

    // A menu opens when its trigger is pressed, and the open menu stops
    // pointer events on the rest of the page, so the click that follows
    // lands on <html>. Its keys open it without a click at all.
    const handlePointerDown = (event: PointerEvent) => {
      if (event.button !== 0 || event.ctrlKey) return
      if (!(event.target instanceof Element)) return
      const trigger = event.target.closest(MENU_TRIGGER_SELECTOR)
      if (trigger instanceof HTMLElement) trackPress(trigger, event)
    }

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.repeat || (event.key !== 'Enter' && event.key !== ' ')) return
      if (!(event.target instanceof Element)) return
      const trigger = event.target.closest(MENU_TRIGGER_SELECTOR)
      if (trigger instanceof HTMLElement) trackPress(trigger, event)
    }

    const trackPress = (
      element: HTMLElement,
      event: MouseEvent | KeyboardEvent,
    ) => {
      if (
        element instanceof HTMLButtonElement &&
        (element.disabled || element.ariaDisabled === 'true')
      ) {
        return
      }

      const skip = shouldSkipAnalytics(element)
      const baseEventName = getBaseClickEventName(element)
      const dynamic = getDynamicEvent(element, baseEventName)
      // Before the click navigates, so the page it opens can read its source.
      // Every control counts, so an older tagged click never takes credit;
      // one tracked by hand remembers its own action after this.
      rememberAnalyticsAction(
        !skip && typeof dynamic.props.action === 'string'
          ? dynamic.props.action
          : UNTAGGED_ACTION,
      )
      if (skip) return
      const props = { ...getClickProps(element, event), ...dynamic.props }
      deferAfterPaint(() => {
        track(dynamic.eventName, props)
      })
    }

    const handleChange = (event: Event) => {
      if (!isHTMLElement(event.target)) return
      const element = event.target.closest<HTMLElement>(CHANGE_SELECTOR)
      if (!element || shouldSkipAnalytics(element)) return

      const dynamic = getDynamicEvent(element, 'Control Changed')
      const props = { ...getChangeProps(element), ...dynamic.props }
      deferAfterPaint(() => {
        track(dynamic.eventName, props)
      })
    }

    const handleSubmit = (event: SubmitEvent) => {
      if (!isFormElement(event.target) || shouldSkipAnalytics(event.target))
        return
      deferAfterPaint(() => {
        track('Form Submitted', getFormProps())
      })
    }

    // Capture: before the app's own handlers, so a control tracked by hand
    // can remember its action after this one.
    document.addEventListener('click', handleClick, true)
    document.addEventListener('pointerdown', handlePointerDown, true)
    document.addEventListener('keydown', handleKeyDown, true)
    document.addEventListener('change', handleChange)
    document.addEventListener('submit', handleSubmit)

    document.querySelectorAll<HTMLElement>(DIALOG_SELECTOR).forEach(observeDialog)

    let observeCancelled = false
    const domObserver = new MutationObserver((mutations) => {
      deferAfterPaint(() => {
        if (observeCancelled) return
        mutations.forEach((mutation) => {
          mutation.addedNodes.forEach((node) => {
            if (!(node instanceof Element)) return
            getDialogElements(node).forEach(observeDialog)
          })

          mutation.removedNodes.forEach((node) => {
            if (!(node instanceof Element)) return
            getDialogElements(node).forEach((dialog) => {
              unobserveDialog(dialog)
              if (!activeDialogs.has(dialog)) return
              activeDialogs.delete(dialog)
              trackDeferred('Dialog Closed', getDialogProps(dialog))
            })
          })
        })
      })
    })

    domObserver.observe(document.body, {
      childList: true,
      subtree: true,
    })

    return () => {
      observeCancelled = true
      document.removeEventListener('click', handleClick, true)
      document.removeEventListener('pointerdown', handlePointerDown, true)
      document.removeEventListener('keydown', handleKeyDown, true)
      document.removeEventListener('change', handleChange)
      document.removeEventListener('submit', handleSubmit)
      domObserver.disconnect()
      dialogObservers.forEach((observer) => observer.disconnect())
      dialogObservers.clear()
    }
  }, [track])
}
