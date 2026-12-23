// Before first paint, so a saved theme never flashes the other one (see src/theme.ts).
try {
  var p = localStorage.getItem('carrova-theme');
} catch (e) {}
var s =
  p === 'light' || p === 'dark'
    ? p
    : matchMedia('(prefers-color-scheme: dark)').matches
      ? 'dark'
      : 'light';
document.documentElement.dataset.theme = s;
document.querySelector('meta[name=theme-color]').content = s === 'dark' ? '#0D0E11' : '#FFFFFF';
