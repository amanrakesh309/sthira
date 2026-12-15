import { beforeAll, describe, expect, it } from 'vitest';
import { execFileSync } from 'node:child_process';

type Sample = { palette: string; mode: string; ratios: { pair: string; ratio: number; minimum: number }[] };
let samples: Sample[];
beforeAll(() => {
  // Resolve the actual stylesheet in isolated CSSOM rather than duplicate tokens
  // in the test. These role checks are separate from rendered element contrast.
  samples = JSON.parse(execFileSync(process.execPath, ['--input-type=module', '-e', `
    import { JSDOM } from 'jsdom';
    import { readFileSync } from 'node:fs';
    const page = new JSDOM('<html><head></head><body></body></html>');
    const style = page.window.document.createElement('style');
    style.textContent = readFileSync('src/styles/sthira-theme-tokens.css', 'utf8');
    page.window.document.head.append(style);
    function luminance(hex) {
      const c = hex.trim().slice(1).match(/../g).map(x => parseInt(x, 16) / 255)
        .map(x => x <= .04045 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4);
      return .2126 * c[0] + .7152 * c[1] + .0722 * c[2];
    }
    const samples = [];
    for (const palette of ['white', 'sky', 'meadow', 'paper', 'sakura', 'light-brown']) {
      for (const mode of ['light', 'dark']) {
        const root = page.window.document.documentElement;
        root.dataset.palette = palette; root.dataset.theme = mode; root.classList.toggle('dark', mode === 'dark');
        const css = page.window.getComputedStyle(root);
        const value = key => luminance(css.getPropertyValue('--sthira-' + key));
        const ratios = [];
        const add = (foreground, background, minimum) => {
          const a = value(foreground), b = value(background);
          ratios.push({ pair: foreground + '/' + background, ratio: (Math.max(a, b) + .05) / (Math.min(a, b) + .05), minimum });
        };
        for (const foreground of ['text', 'text-muted', 'text-subtle']) {
          for (const background of ['app', 'canvas', 'surface', 'surface-raised', 'surface-muted', 'sidebar', 'rail', 'document-surface', 'primary-tint']) add(foreground, background, 4.5);
        }
        add('on-primary', 'primary', 4.5); add('on-primary', 'primary-hover', 4.5);
        add('warning-text', 'warning-bg', 4.5); add('danger', 'canvas', 4.5);
        add('focus', 'canvas', 3);
        samples.push({ palette, mode, ratios });
      }
    }
    process.stdout.write(JSON.stringify(samples)); page.window.close();
  `], { cwd: process.cwd(), encoding: 'utf8' }));
});

describe('New palette semantic role contrast', () => {
  for (const palette of ['white', 'sky', 'meadow', 'paper', 'sakura', 'light-brown']) {
    for (const mode of ['light', 'dark']) {
      it(`${palette} ${mode} keeps text, actions and focus readable`, () => {
        const sample = samples.find(row => row.palette === palette && row.mode === mode);
        expect(sample).toBeDefined();
        for (const pair of sample!.ratios) expect(pair.ratio, pair.pair).toBeGreaterThanOrEqual(pair.minimum);
      });
    }
  }
});
