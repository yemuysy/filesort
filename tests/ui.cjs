// Run against a scratch copy only. No native IPC or real installations.
const fs = require('node:fs'),
  path = require('node:path'),
  os = require('node:os');
const { spawnSync } = require('node:child_process');
const { pathToFileURL } = require('node:url');
const browser = process.argv[2];
if (!browser) throw Error('Pass a Chrome or Chromium executable / 请指定 Chrome 或 Chromium 路径');
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'filesort-test-'));
try {
  for (const x of [
    'app.js',
    'updates.js',
    'memory.js',
    'messages.js',
    'keys.js',
    'settings.js',
    'style.css',
    'desk.css',
    'desk.js',
    'box-hub.js',
    'box.css',
    'box.js',
  ])
    fs.copyFileSync('ui/' + x, path.join(dir, x));
  fs.copyFileSync('tests/ime.js', path.join(dir, 'ime.js'));
  fs.copyFileSync('tests/desktop.js', path.join(dir, 'desktop.js'));
  fs.copyFileSync('tests/boxes.js', path.join(dir, 'boxes.js'));
  const settings = path.join(dir, 'settings.html');
  fs.writeFileSync(
    settings,
    fs.readFileSync('ui/settings.html', 'utf8')
      .replace('<script defer', '<script src="ime.js"></script><script defer'),
  );
  const sample = path.join(dir, 'box.html');
  fs.writeFileSync(
    sample,
    fs
      .readFileSync('ui/box.html', 'utf8')
      .replace('<script defer', '<script src="ime.js"></script><script src="boxes.js"></script><script defer'),
  );
  const file = path.join(dir, 'test.html');
  fs.writeFileSync(
    file,
    fs
      .readFileSync('ui/index.html', 'utf8')
      .replace('<script defer', '<script src="ime.js"></script><script src="desktop.js"></script><script defer'),
  );
  for (const [key, width, dark] of [
    ['zh-slider-0', 330, false],
    ['en-slider-1', 500, true],
    ['zh-settings', 450, false],
    ['en-settings', 540, true],
    ['zh', 1130, false],
    ['zh-win-desk', 1130, false],
    ['en-win-desk', 900, true],
    ['zh-desk', 1130, false],
    ['en-desk', 1130, true],
    ['zh-desk-small', 900, true],
    ['en-desk-small', 900, false],
    ['en-preview', 900, true],
    ['en-history', 900, false],
    ['zh-preview', 900, true],
  ]) {
    const args = [
      '--headless=new',
      '--disable-gpu',
      '--no-first-run',
      '--disable-background-networking',
      '--disable-extensions',
      '--disable-sync',
      '--user-data-dir=' + path.join(dir, key),
      '--window-size=' + width + ',590',
      '--virtual-time-budget=4800',
      '--dump-dom',
    ];
    if (dark) args.push('--force-dark-mode');
    const page = key.includes('slider') ? sample : key.includes('settings') ? settings : file;
    const p = spawnSync(
      browser,
      [...args, pathToFileURL(page).href + '#' + key],
      {
        encoding: 'utf8',
        windowsHide: true,
        timeout: 30000,
      },
    );
    if (p.status !== 0 || !p.stdout.includes('data-qa="pass"'))
      throw Error(key + ' ' + (p.error || p.stdout?.match(/data-qa="[^"]+"/)?.[0] || p.stderr));
    if (key.includes('slider')) {
      const start = p.stdout.match(/data-visible-start="(\d+)"/)?.[1];
      const end = p.stdout.match(/data-visible-end="(\d+)"/)?.[1];
      if (!start || !end) throw Error('缺少图标计数 / Missing icon counts');
      console.log('OK', key, 'icons / 图标', start, end);
    } else console.log('OK', key);
  }
} finally {
  fs.rmSync(dir, { recursive: true, force: true, maxRetries: 3, retryDelay: 250 });
}
