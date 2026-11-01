/** A treemap: boxes whose areas are in proportion to the weights, as square as it can make them (the squarified layout). */

export interface TreemapItem {
  id: string;
  weight: number;
}

export interface TreemapBox {
  id: string;
  /** Position and size in the units of the area given (a percentage when it is 100 × 100). */
  x: number;
  y: number;
  w: number;
  h: number;
}

/** The worst ratio of long side to short side in a row of areas laid along a side of length `side`. */
function worst(row: readonly number[], side: number): number {
  const sum = row.reduce((a, b) => a + b, 0);
  if (sum <= 0 || side <= 0) return Infinity;
  const max = Math.max(...row);
  const min = Math.min(...row);
  return Math.max((side * side * max) / (sum * sum), (sum * sum) / (side * side * min));
}

/** Lays the items out in a `width` × `height` area. Items with no weight get no box; the biggest comes first. */
export function treemap(items: readonly TreemapItem[], width: number, height: number): TreemapBox[] {
  const list = items.filter((i) => i.weight > 0).sort((a, b) => b.weight - a.weight || a.id.localeCompare(b.id));
  const total = list.reduce((a, i) => a + i.weight, 0);
  if (list.length === 0 || total <= 0 || width <= 0 || height <= 0) return [];
  // The areas, in the units of the area given.
  const areas = list.map((i) => (i.weight / total) * width * height);
  const boxes: TreemapBox[] = [];
  let x = 0;
  let y = 0;
  let w = width;
  let h = height;
  let i = 0;
  while (i < list.length) {
    // Rows go along the shorter side; add items while the worst box does not get worse.
    const side = Math.min(w, h);
    const row: number[] = [areas[i]];
    let j = i + 1;
    while (j < list.length && worst([...row, areas[j]], side) <= worst(row, side)) {
      row.push(areas[j]);
      j++;
    }
    const sum = row.reduce((a, b) => a + b, 0);
    const thickness = sum / side;
    let offset = 0;
    for (let k = 0; k < row.length; k++) {
      const length = row[k] / thickness;
      boxes.push(
        w >= h
          ? { id: list[i + k].id, x, y: y + offset, w: thickness, h: length }
          : { id: list[i + k].id, x: x + offset, y, w: length, h: thickness },
      );
      offset += length;
    }
    if (w >= h) {
      x += thickness;
      w -= thickness;
    } else {
      y += thickness;
      h -= thickness;
    }
    i = j;
  }
  return boxes;
}

/** The items that are each under `minShare` of the whole (0.02 = 2%) added up as one, kept last, with `restId` as its id; a single one is left as it is. */
export function groupSmall(items: readonly TreemapItem[], minShare: number, restId: string): TreemapItem[] {
  const total = items.reduce((a, i) => a + Math.max(0, i.weight), 0);
  if (total <= 0) return [];
  const big = items.filter((i) => i.weight / total >= minShare);
  const small = items.filter((i) => i.weight > 0 && i.weight / total < minShare);
  if (small.length < 2) return [...big, ...small];
  return [...big, { id: restId, weight: small.reduce((a, i) => a + i.weight, 0) }];
}

/** How much a box of the map can say, from its size in pixels: nothing, the name and size, or one more line. */
export function boxDetail(widthPx: number, heightPx: number): 0 | 1 | 2 {
  if (widthPx < 78 || heightPx < 50) return 0;
  return widthPx >= 120 && heightPx >= 100 ? 2 : 1;
}
