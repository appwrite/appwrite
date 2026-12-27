import type {
  BoardCategory,
  BoardProduct,
} from '@/components/pages/home/product-variations/useBoardProducts'
import { cn } from '@/lib/utils'

const UNIT = 70
const COS = 0.866
const SIN = 0.31
const SIZE = 4
const PLATE = 14
const BLOCK = 20
const LIFT = 24
const GAP = 186
/** The stack opens this far above the active layer, so the plate over it never covers the lifted block. */
const OPEN = 44
const CENTER_X = 330
/** Room above the first plate for a lifted block. */
const TOP = 72
/** Drawn at 1:1, so the layers line up with the rows of names beside them. */
const HEIGHT = TOP + GAP * 3 + SIZE * 2 * SIN * UNIT + OPEN / 2 + 18
/** The pointer line meets its caption this far above the layer, inside the opening. */
const LEADER = 43

type Point = [x: number, y: number, z: number]

function project([x, y, z]: Point, originY: number) {
  return [CENTER_X + (x - y) * COS * UNIT, originY + (x + y) * SIN * UNIT - z] as const
}

function path(points: Point[], originY: number) {
  return `${points
    .map((point, index) => `${index ? 'L' : 'M'}${project(point, originY).map((value) => value.toFixed(1)).join(' ')}`)
    .join(' ')}Z`
}

type BoxProps = {
  x: number
  y: number
  width: number
  depth: number
  bottom: number
  height: number
  originY: number
  tone: 'plate' | 'block' | 'active'
}

const FACES: Record<BoxProps['tone'], { top: string; left: string; right: string; edge: string }> = {
  plate: {
    top: 'fill-[#f6f6f9] dark:fill-[#202024]',
    left: 'fill-[#dfdfe7] dark:fill-[#17171a]',
    right: 'fill-[#d2d2dc] dark:fill-[#131316]',
    edge: 'stroke-black/10 dark:stroke-white/10',
  },
  block: {
    top: 'fill-white dark:fill-[#2f2f35]',
    left: 'fill-[#e6e6ee] dark:fill-[#25252a]',
    right: 'fill-[#d9d9e3] dark:fill-[#1c1c20]',
    edge: 'stroke-black/12 dark:stroke-white/12',
  },
  active: {
    top: 'fill-[#fd366e]',
    left: 'fill-[#d11f54]',
    right: 'fill-[#a51541]',
    edge: 'stroke-[#ff7ba1]',
  },
}

function Box({ x, y, width, depth, bottom, height, originY, tone }: BoxProps) {
  const top = bottom + height
  const [x2, y2] = [x + width, y + depth]
  const face = FACES[tone]
  return (
    <g className={face.edge} strokeWidth="1" strokeLinejoin="round">
      <path
        className={face.left}
        d={path([[x, y2, bottom], [x2, y2, bottom], [x2, y2, top], [x, y2, top]], originY)}
      />
      <path
        className={face.right}
        d={path([[x2, y, bottom], [x2, y2, bottom], [x2, y2, top], [x2, y, top]], originY)}
      />
      <path
        className={face.top}
        d={path([[x, y, top], [x2, y, top], [x2, y2, top], [x, y2, top]], originY)}
      />
    </g>
  )
}

type Slot = {
  x: number
  y: number
  width: number
  depth: number
  /** The corner its pointer line leaves from: the one that takes the line past every other icon. */
  leaves: 'back' | 'right'
}

const INSET = 0.1

/** Two products share a layer half each; seven fill eight cells, with the database twice as wide. */
function getSlots(products: BoardProduct[]): Slot[] {
  if (products.length <= 2) {
    return products.map((_, index) => ({
      x: index * 2,
      y: 0,
      width: 2,
      depth: 4,
      leaves: index ? 'back' : 'right',
    }))
  }
  const cells: Slot[] = []
  let cursor = 0
  for (const product of products) {
    const span = product.id === 'databases' ? 2 : 1
    const [x, y] = [cursor % 4, Math.floor(cursor / 4) * 2]
    const leaves = x >= 2 || (x === 0 && y > 0) ? 'back' : 'right'
    cells.push({ x, y, width: span, depth: 2, leaves })
    cursor += span
  }
  return cells
}

function getBox(slot: Slot) {
  return {
    x: slot.x + INSET,
    y: slot.y + INSET,
    width: slot.width - INSET * 2,
    depth: slot.depth - INSET * 2,
  }
}

function Block({
  product,
  slot,
  originY,
  isActive,
}: {
  product: BoardProduct
  slot: Slot
  originY: number
  isActive: boolean
}) {
  const bottom = PLATE + (isActive ? LIFT : 0)
  const [cx, cy] = project(
    [slot.x + slot.width / 2, slot.y + slot.depth / 2, bottom + BLOCK],
    originY,
  )
  const scale = slot.width === 2 && slot.depth === 4 ? 3.4 : 2.1
  const Icon = product.icon

  return (
    <g>
      <Box
        {...getBox(slot)}
        bottom={bottom}
        height={BLOCK}
        originY={originY}
        tone={isActive ? 'active' : 'block'}
      />
      {/* The icon lies flat on the block's top face. */}
      <g
        transform={`matrix(${COS * scale} ${SIN * scale} ${-COS * scale} ${SIN * scale} ${cx} ${cy})`}
        className={cn(
          isActive
            ? 'text-white'
            : 'text-foreground/25 group-data-[active]:text-foreground/55 dark:text-foreground/30 dark:group-data-[active]:text-foreground/60',
        )}
      >
        <g className="rtl:[transform:scaleX(-1)]">
          <Icon x={-12} y={-12} width={24} height={24} strokeWidth={1.4} aria-hidden />
        </g>
      </g>
    </g>
  )
}

/** The place a lifted block leaves behind, with its light still in it. */
function Hollow({ slot, originY }: { slot: Slot; originY: number }) {
  const { x, y, width, depth } = getBox(slot)
  const [cx, cy] = project([x + width / 2, y + depth / 2, PLATE], originY)
  const radius = (slot.width + slot.depth) * UNIT * 0.5
  return (
    <>
      <path
        className="fill-black/25 dark:fill-black/60"
        d={path([[x, y, PLATE], [x + width, y, PLATE], [x + width, y + depth, PLATE], [x, y + depth, PLATE]], originY)}
      />
      <ellipse cx={cx} cy={cy} rx={radius * COS} ry={radius * SIN} fill="url(#stack-glow)" />
    </>
  )
}

/** From the lifted block to its caption: it carries on along one of the block's edges, then turns level. */
function Leader({ slot, originY }: { slot: Slot; originY: number }) {
  const { x, y, width } = getBox(slot)
  const corner = slot.leaves === 'back' ? x : x + width
  const [startX, startY] = project([corner, y, PLATE + LIFT + BLOCK], originY)
  const level = originY - LEADER
  const turn = startX + (startY - level) * (COS / SIN)
  return (
    <path
      className="stroke-[#fd366e] max-xl:hidden"
      fill="none"
      strokeWidth="1.5"
      strokeLinejoin="round"
      d={`M${startX.toFixed(1)} ${startY.toFixed(1)} L${turn.toFixed(1)} ${level} H680`}
    />
  )
}

/** The exploded view. Everything is drawn once per state, so a hover is a single repaint. */
export function Layers({ layers, activeId }: { layers: BoardCategory[]; activeId: string }) {
  const activeLayer = layers.findIndex((category) =>
    category.products.some((product) => product.id === activeId),
  )
  return (
    <svg
      viewBox={`40 0 640 ${Math.round(HEIGHT)}`}
      preserveAspectRatio="xMaxYMin meet"
      className="h-auto w-full rtl:-scale-x-100"
      aria-hidden
    >
      <defs>
        <radialGradient id="stack-glow">
          <stop offset="0" stopColor="#fd366e" stopOpacity="0.55" />
          <stop offset="1" stopColor="#fd366e" stopOpacity="0" />
        </radialGradient>
      </defs>
      {/* Bottom layer first, so the upper plates overlap it. */}
      {[...layers].reverse().map((category) => {
        const index = layers.indexOf(category)
        const originY = TOP + index * GAP + (index < activeLayer ? -OPEN / 2 : OPEN / 2)
        const slots = getSlots(category.products)
        const activeIndex = category.products.findIndex((product) => product.id === activeId)
        const active = category.products[activeIndex]
        return (
          <g key={category.id} className="group" data-active={active ? '' : undefined}>
            <Box x={0} y={0} width={SIZE} depth={SIZE} bottom={0} height={PLATE} originY={originY} tone="plate" />
            {active ? <Hollow slot={slots[activeIndex]} originY={originY} /> : null}
            {category.products.map((product, productIndex) =>
              product === active ? null : (
                <Block
                  key={product.id}
                  product={product}
                  slot={slots[productIndex]}
                  originY={originY}
                  isActive={false}
                />
              ),
            )}
            {active ? (
              <>
                <Leader slot={slots[activeIndex]} originY={originY} />
                <Block product={active} slot={slots[activeIndex]} originY={originY} isActive />
              </>
            ) : null}
          </g>
        )
      })}
    </svg>
  )
}
