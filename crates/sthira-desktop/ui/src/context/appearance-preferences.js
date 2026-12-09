/* One resolver for prepaint and React. This script never writes preferences. */
(function (browser) {
  if (!browser) return;
  var modes = ['light', 'dark', 'system'];
  var palettes = ['default', 'white', 'sky', 'meadow', 'paper', 'sakura', 'light-brown'];
  function parseTheme(value) { return modes.indexOf(value) >= 0 ? value : null; }
  function parsePalette(value) {
    if (value === 'sthira') return 'default';
    return palettes.indexOf(value) >= 0 ? value : null;
  }
  function saved(key) {
    try { return browser.localStorage.getItem(key); } catch (_) { return null; }
  }
  function systemIsDark() {
    try { return !!browser.matchMedia('(prefers-color-scheme: dark)').matches; } catch (_) { return false; }
  }
  function read() {
    var params = new URLSearchParams(browser.location.search);
    return {
      theme: parseTheme(params.get('theme')) || parseTheme(saved('sthira_theme')) || 'light',
      palette: parsePalette(params.get('palette')) || parsePalette(saved('sthira_palette')) || 'default'
    };
  }
  function resolve(theme, dark) { return theme === 'system' ? (dark ? 'dark' : 'light') : theme; }
  function apply(theme, palette, dark) {
    var root = browser.document.documentElement;
    var resolved = resolve(theme, dark);
    root.classList.toggle('dark', resolved === 'dark');
    root.setAttribute('data-theme', resolved);
    root.setAttribute('data-palette', palette);
    root.style.colorScheme = resolved;
  }
  browser.SthiraAppearance = {
    parseTheme: parseTheme, parsePalette: parsePalette, read: read,
    resolve: resolve, apply: apply, systemIsDark: systemIsDark
  };
  var initial = read();
  apply(initial.theme, initial.palette, systemIsDark());
})(typeof window === 'undefined' ? null : window);
