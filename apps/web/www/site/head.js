const d = document.documentElement;
d.classList.add('js');
d.dataset.theme = 'night';
if (d.dataset.draft === 'a' && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
  d.classList.add('intro');
  setTimeout(() => {
    if (!window.mrIntro) d.classList.remove('intro');
  }, 4000);
}
