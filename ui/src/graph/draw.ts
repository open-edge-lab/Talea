import type { Edge, HistoryRow } from '../generated/api';
import type { GraphColors } from './colors';
import { type LaneGeometry, laneX, ROW_HEIGHT, rowY } from './geometry';

const LINE_WIDTH = 2;
const TRUNK_WIDTH = 4;
const DIMMED = 0.35;

/** Riga da disegnare, o `null` se i suoi dati stanno arrivando. */
export interface DrawnRow {
  readonly row: HistoryRow;
  readonly isHead: boolean;
  /** Ha un'etichetta a sinistra, da collegare al nodo. */
  readonly hasLabel: boolean;
  /** Fuori dai risultati della ricerca in corso. */
  readonly isDimmed: boolean;
}

export interface Scene {
  readonly rows: readonly (DrawnRow | null)[];
  /** Riga delle modifiche locali e del commit da cui partono, contando dalla prima disegnata. */
  readonly changes: { readonly from: number; readonly to: number } | null;
  readonly isSearching: boolean;
  readonly colors: GraphColors;
  readonly geometry: LaneGeometry;
}

/** Ciò che serve per disegnare qualsiasi elemento. */
type Style = Pick<Scene, 'colors' | 'geometry'>;

/** Disegna linee e nodi. I testi stanno nella pagina, sotto il canvas. */
export function drawGraph(context: CanvasRenderingContext2D, scene: Scene): void {
  const { rows, changes, isSearching } = scene;
  context.lineCap = 'butt';
  for (const [index, drawn] of rows.entries()) {
    if (drawn?.hasLabel === true) {
      drawConnector(context, drawn, index, scene);
    }
  }
  context.globalAlpha = isSearching === true ? DIMMED : 1;
  if (changes !== null) {
    drawDashedTrunk(context, changes, scene);
  }
  // Il tronco passa sopra alle altre linee.
  for (const isTrunk of [false, true]) {
    for (const [index, drawn] of rows.entries()) {
      for (const edge of drawn?.row.edges ?? []) {
        if ((edge.color === 0) === isTrunk) {
          drawEdge(context, edge, index, drawn?.row.lane ?? 0, scene);
        }
      }
    }
  }
  context.setLineDash([]);
  for (const [index, drawn] of rows.entries()) {
    if (drawn !== null) {
      context.globalAlpha = drawn.isDimmed === true ? DIMMED : 1;
      drawNode(context, drawn, index, scene);
    }
  }
  context.globalAlpha = 1;
  if (changes !== null) {
    drawChanges(context, changes.from, scene);
  }
}

function colorOf(colors: GraphColors, color: number): string {
  return colors.lanes[color] ?? colors.surface;
}

function drawConnector(
  context: CanvasRenderingContext2D,
  { row }: DrawnRow,
  index: number,
  { colors, geometry }: Style,
): void {
  context.beginPath();
  context.globalAlpha = 0.5;
  context.lineWidth = 1.25;
  context.strokeStyle = colorOf(colors, row.color);
  context.moveTo(0, rowY(index));
  context.lineTo(laneX(row.lane, geometry), rowY(index));
  context.stroke();
}

function drawEdge(
  context: CanvasRenderingContext2D,
  edge: Edge,
  index: number,
  nodeLane: number,
  { colors, geometry }: Style,
): void {
  const [top, bottom] = [rowY(index), rowY(index + 1)];
  const [start, end] = [laneX(edge.from, geometry), laneX(edge.to, geometry)];
  context.beginPath();
  context.strokeStyle = colorOf(colors, edge.color);
  context.lineWidth = edge.color === 0 ? TRUNK_WIDTH : LINE_WIDTH;
  context.setLineDash(edge.style === 'dashed' ? [4, 4] : []);
  context.moveTo(start, top);
  const bend = ROW_HEIGHT * 0.32;
  if (start === end) {
    context.lineTo(end, bottom);
  } else if (edge.from === nodeLane) {
    // Esce dal nodo di lato e poi scende lungo la propria corsia, come un ramo dal fusto.
    context.bezierCurveTo(start + (end - start) * 0.7, top + 3, end, top + bend, end, bottom);
  } else {
    const side = end + (start - end) * 0.7;
    context.bezierCurveTo(start, bottom - bend, side, bottom - 3, end, bottom);
  }
  context.stroke();
}

function drawNode(
  context: CanvasRenderingContext2D,
  { row, isHead }: DrawnRow,
  index: number,
  { colors, geometry }: Style,
): void {
  const [x, y] = [laneX(row.lane, geometry), rowY(index)];
  const color = colorOf(colors, row.color);
  context.beginPath();
  context.strokeStyle = color;
  context.fillStyle = row.kind === 'commit' && isHead === false ? color : colors.surface;
  context.lineWidth = isHead === true ? 2.5 : LINE_WIDTH;
  if (row.kind === 'stash') {
    context.roundRect(x - 4.5, y - 4.5, 9, 9, 2);
  } else {
    const radius = isHead === true ? 7 : row.kind === 'merge' ? 3.8 : 4.6;
    context.arc(x, y, radius, 0, 2 * Math.PI);
  }
  context.fill();
  context.stroke();
  if (isHead === true) {
    context.beginPath();
    context.fillStyle = color;
    context.arc(x, y, 3, 0, 2 * Math.PI);
    context.fill();
  }
}

/** Dal commit corrente alle modifiche che ne diventeranno il figlio. */
function drawDashedTrunk(
  context: CanvasRenderingContext2D,
  changes: { readonly from: number; readonly to: number },
  { colors, geometry }: Style,
): void {
  context.beginPath();
  context.strokeStyle = colorOf(colors, 0);
  context.lineWidth = TRUNK_WIDTH;
  context.setLineDash([4, 4]);
  context.moveTo(laneX(0, geometry), rowY(changes.from));
  context.lineTo(laneX(0, geometry), rowY(changes.to));
  context.stroke();
  context.setLineDash([]);
}

function drawChanges(
  context: CanvasRenderingContext2D,
  row: number,
  { colors, geometry }: Style,
): void {
  context.beginPath();
  context.strokeStyle = colorOf(colors, 0);
  context.fillStyle = colors.surface;
  context.lineWidth = LINE_WIDTH;
  context.setLineDash([3, 2.6]);
  context.arc(laneX(0, geometry), rowY(row), 6, 0, 2 * Math.PI);
  context.fill();
  context.stroke();
  context.setLineDash([]);
}
