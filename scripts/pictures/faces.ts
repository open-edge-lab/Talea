import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromium } from '@playwright/test';

/** Sfondo, capelli, pelle, vestito. */
const COLOURS: readonly (readonly [string, string, string, string])[] = [
  ['#f2c14e', '#5b2e1f', '#f3c9a5', '#2f6f73'],
  ['#8fc1b5', '#1f1a17', '#e0ac7e', '#d1495b'],
  ['#d9a5b3', '#241815', '#a9714b', '#3d5a80'],
  ['#9db4d6', '#b5651d', '#f6d3b8', '#5a7d3a'],
];

/** Disegna un volto per ognuno, tutti diversi. Restituisce dove si trovano i file. */
export async function drawFaces(names: readonly string[]): Promise<ReadonlyMap<string, string>> {
  const folder = mkdtempSync(join(tmpdir(), 'talea-faces-'));
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 128, height: 128 } });
  const files = new Map<string, string>();
  for (const [index, name] of names.entries()) {
    const file = join(folder, `${name}.png`);
    await page.setContent(`<style>body { margin: 0 }</style>${face(index)}`);
    await page.locator('svg').screenshot({ path: file });
    files.set(name, file);
  }
  await browser.close();
  return files;
}

function face(index: number): string {
  const [background, hair, skin, dress] = COLOURS[index % COLOURS.length] ?? ['', '', '', ''];
  const isLong = index % 2 === 0;
  return `<svg width="128" height="128" viewBox="0 0 64 64">
    <rect width="64" height="64" fill="${background}"/>
    ${isLong ? `<rect x="15" y="14" width="34" height="38" rx="16" fill="${hair}"/>` : ''}
    <path d="M8 66c2-16 12-20 24-20s22 4 24 20z" fill="${dress}"/>
    <rect x="27" y="38" width="10" height="13" rx="5" fill="${skin}"/>
    <ellipse cx="32" cy="29" rx="11.5" ry="13.5" fill="${skin}"/>
    <path d="M19.5 28c-1-14 6-18 12.5-18s13.5 4 12.5 18c-2-7-6-10-12.5-10s-10.5 3-12.5 10z" fill="${hair}"/>
  </svg>`;
}
