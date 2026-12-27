// Runs before the page is drawn, so a chosen theme does not flash.
try {
  const theme = localStorage.getItem('theme');
  if (theme) document.documentElement.dataset.theme = theme;
  // A Thai browser that opens the English front page goes to the Thai one,
  // unless a language was chosen before.
  const chosen = localStorage.getItem('lang');
  if (location.pathname === '/' && !document.referrer.startsWith(location.origin) && (chosen ? chosen === 'th' : navigator.language.startsWith('th'))) {
    location.replace('/th/');
  }
} catch { /* storage may be blocked */ }
document.documentElement.classList.add('js');
