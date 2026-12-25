import { useLayoutEffect, useRef } from 'react';
import { drawGraph, type Scene } from './draw';
import { ROW_HEIGHT } from './geometry';

/**
 * Linee e nodi delle righe disegnate.
 *
 * Sta nella parte che scorre, insieme ai testi: così non resta mai indietro rispetto a loro.
 */
export function GraphCanvas(props: {
  readonly scene: Scene;
  /** Prima riga disegnata. */
  readonly first: number;
}) {
  const { scene, first } = props;
  const { width } = scene.geometry;
  const canvas = useRef<HTMLCanvasElement>(null);
  const height = scene.rows.length * ROW_HEIGHT;

  useLayoutEffect(() => {
    const element = canvas.current;
    const context = element?.getContext('2d') ?? null;
    if (element === null || context === null) {
      return;
    }
    const ratio = window.devicePixelRatio;
    element.width = Math.round(width * ratio);
    element.height = Math.round(height * ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    drawGraph(context, scene);
  }, [scene, width, height]);

  return (
    <div
      aria-hidden="true"
      className="graph-canvas"
      style={{ top: first * ROW_HEIGHT, width, height }}
    >
      <canvas ref={canvas} className="size-full" />
    </div>
  );
}
