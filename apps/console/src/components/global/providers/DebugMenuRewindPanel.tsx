import { Link } from '@tanstack/react-router'
import { RewindRigControls } from '@/components/global/providers/RewindRigControls'
import { Button } from '@/components/ui/button'

/** Rewind's rig, for when the page itself is not open. */
export function DebugMenuRewindPanel() {
  return (
    <div className="space-y-3 px-1 py-1" aria-label="Rewind data">
      <RewindRigControls />
      <div className="px-3 pb-2">
        <Button asChild variant="outline" size="sm" className="w-full">
          <Link to="/rewind">Open Rewind</Link>
        </Button>
      </div>
    </div>
  )
}
