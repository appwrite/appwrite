import { useMemo, type ComponentProps } from 'react'
import { Link } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import { AI_PRODUCT_ICON } from '@/lib/ai/product-icon'
import { useT } from '@/lib/i18n/translate'
import { ServiceHeader } from '../../shared/ServiceHeader'
import {
  getGatewayServiceTabs,
  type GatewayServiceTabId,
} from './gateway-service-tabs'

type GatewayServiceHeaderProps = Omit<
  ComponentProps<typeof ServiceHeader>,
  'title' | 'tabs' | 'activeTab' | 'titleRightContent'
> & {
  projectId: string
  activeTab: GatewayServiceTabId
}

/**
 * Header of the Gateway service pages: the title, the service tabs and the
 * link to the generations sent through the Gateway. Each page adds its own
 * toolbar through the `ServiceHeader` props.
 */
export function GatewayServiceHeader({
  projectId,
  activeTab,
  ...props
}: GatewayServiceHeaderProps) {
  const t = useT()
  const { features } = useConsoleProfile()
  const tabs = useMemo(
    () =>
      getGatewayServiceTabs(projectId).map((tab) => ({
        ...tab,
        label: t(tab.label),
      })),
    [projectId, t],
  )

  return (
    <ServiceHeader
      title={t('Gateway')}
      tabs={tabs}
      activeTab={activeTab}
      fullWidthBorder
      titleRightContent={
        features.ai ? (
          <Button
            variant="outline"
            size="sm"
            className="h-8 text-[13px]"
            asChild
          >
            <Link to="/projects/$projectId/ai" params={{ projectId }}>
              <AI_PRODUCT_ICON className="me-1.5 h-3.5 w-3.5" />
              {t('View generations')}
            </Link>
          </Button>
        ) : undefined
      }
      {...props}
    />
  )
}
