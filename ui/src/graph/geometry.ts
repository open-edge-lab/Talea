/** Misure del grafo, in punti. */
export const ROW_HEIGHT = 28;
const LANE_WIDTH = 16;
const NARROWEST_LANE = 5;
const MARGIN = 18;
const FEWEST_LANES = 3;
/** Fino a qui le corsie hanno la larghezza piena; oltre si stringono per restare nella colonna. */
const COMFORTABLE_LANES = 12;

/** Disposizione orizzontale delle corsie. */
export interface LaneGeometry {
  readonly laneWidth: number;
  /** Larghezza della colonna. */
  readonly width: number;
}

export function laneGeometry(laneCount: number): LaneGeometry {
  const lanes = Math.max(FEWEST_LANES, laneCount);
  const widest = COMFORTABLE_LANES * LANE_WIDTH;
  const laneWidth = Math.min(LANE_WIDTH, Math.max(NARROWEST_LANE, widest / lanes));
  return { laneWidth, width: Math.min(widest, (lanes - 1) * laneWidth) + 2 * MARGIN };
}

export function laneX(lane: number, { laneWidth }: LaneGeometry): number {
  return MARGIN + lane * laneWidth;
}

/** Centro di una riga, contando dalla prima disegnata. */
export function rowY(row: number): number {
  return row * ROW_HEIGHT + ROW_HEIGHT / 2;
}
