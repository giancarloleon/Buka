/** Cálculo de posiciones del calendario semanal, separado de la UI para probarlo. */

export type TimedItem = { id: string; start: number; end: number } // minutos desde medianoche local

export type Placed<T extends TimedItem> = T & { lane: number; lanes: number }

/**
 * Coloca los elementos de un día en carriles: los que se solapan van lado a
 * lado; cada grupo de solapes reparte el ancho entre sus carriles.
 */
export function layoutDay<T extends TimedItem>(items: T[]): Placed<T>[] {
  const sorted = [...items].sort((a, b) => a.start - b.start || b.end - a.end)
  const result: Placed<T>[] = []
  let group: Placed<T>[] = []
  let laneEnds: number[] = []
  let groupEnd = -1

  const closeGroup = () => {
    const lanes = laneEnds.length
    for (const item of group) item.lanes = lanes
    result.push(...group)
    group = []
    laneEnds = []
  }

  for (const item of sorted) {
    if (item.start >= groupEnd && group.length > 0) closeGroup()
    let lane = laneEnds.findIndex((end) => end <= item.start)
    if (lane === -1) {
      lane = laneEnds.length
      laneEnds.push(item.end)
    } else {
      laneEnds[lane] = item.end
    }
    group.push({ ...item, lane, lanes: 1 })
    groupEnd = Math.max(groupEnd, item.end)
  }
  if (group.length > 0) closeGroup()
  return result
}

/** "HH:MM" → minutos desde medianoche. */
export function toMinutes(hhmm: string): number {
  const [h = 0, m = 0] = hhmm.split(':').map(Number)
  return h * 60 + m
}

/** Horas visibles: del primer horario de apertura al último cierre, ampliadas para incluir las citas. */
export function visibleHours(
  opens: number[],
  closes: number[],
  items: TimedItem[],
): { from: number; to: number } {
  const starts = [...opens, ...items.map((i) => i.start)]
  const ends = [...closes, ...items.map((i) => i.end)]
  const from = starts.length ? Math.floor(Math.min(...starts) / 60) : 8
  const to = ends.length ? Math.ceil(Math.max(...ends) / 60) : 20
  return { from: Math.max(0, Math.min(from, 23)), to: Math.min(24, Math.max(to, from + 1)) }
}
