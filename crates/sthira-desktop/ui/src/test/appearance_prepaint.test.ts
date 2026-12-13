import { describe, expect, it } from 'vitest';
import { execFileSync } from 'node:child_process';

function boot(search: string, stored: Record<string, string>, dark: boolean) {
  // Exercise the actual Vite HTML hook and script in an isolated browser realm.
  // Node keeps esbuild independent of JSDOM's typed-array globals.
  const output = execFileSync(process.execPath, ['--input-type=module', '-e', `
    import { createServer } from 'vite';
    import { readFileSync } from 'node:fs';
    import { JSDOM } from 'jsdom';
    const input = JSON.parse(readFileSync(0, 'utf8'));
    const server = await createServer({ logLevel: 'silent', server: { middlewareMode: true, watch: null } });
    try {
      const html = await server.transformIndexHtml('/', readFileSync('index.html', 'utf8'));
      const page = new JSDOM(html, { url: 'http://localhost/' + input.search, runScripts: 'outside-only' });
      Object.defineProperty(page.window, 'matchMedia', { value: () => ({ matches: input.dark }) });
      for (const [key, value] of Object.entries(input.stored)) page.window.localStorage.setItem(key, value);
      for (const script of page.window.document.querySelectorAll('script:not([src])')) {
        if (script.type !== 'module') page.window.eval(script.textContent || '');
      }
      const root = page.window.document.documentElement;
      process.stdout.write(JSON.stringify({ theme: root.dataset.theme, palette: root.dataset.palette,
        dark: root.classList.contains('dark'), storedTheme: page.window.localStorage.getItem('sthira_theme'),
        storedPalette: page.window.localStorage.getItem('sthira_palette') }));
      page.window.close();
    } finally { await server.close(); }
  `], { cwd: process.cwd(), encoding: 'utf8', input: JSON.stringify({ search, stored, dark }) });
  return JSON.parse(output) as { theme: string; palette: string; dark: boolean; storedTheme: string; storedPalette: string };
}

describe('Appearance before React mounts', () => {
  it('paints the saved System dark palette without changing stored preferences', () => {
    const page = boot('', { sthira_theme: 'system', sthira_palette: 'sakura' }, true);
    expect(page.theme).toBe('dark');
    expect(page.dark).toBe(true);
    expect(page.palette).toBe('sakura');
    expect(page.storedTheme).toBe('system');
  });

  it('uses valid preview overrides independently and ignores invalid overrides', () => {
    const page = boot('?theme=invalid&palette=sky', { sthira_theme: 'dark', sthira_palette: 'paper' }, false);
    expect(page.theme).toBe('dark');
    expect(page.palette).toBe('sky');
    expect(page.storedPalette).toBe('paper');
  });
});
