const caps = document.querySelector('.caps');
const menu = caps && caps.querySelector('.menu');
if (menu) {
  const set = (open) => {
    caps.classList.toggle('open', open);
    menu.setAttribute('aria-expanded', String(open));
  };
  menu.addEventListener('click', () => set(menu.getAttribute('aria-expanded') !== 'true'));
  caps.addEventListener('click', (e) => {
    if (e.target.closest('a')) set(false);
  });
  addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && caps.classList.contains('open')) {
      set(false);
      menu.focus();
    }
  });
  addEventListener('click', (e) => {
    if (!caps.contains(e.target)) set(false);
  });
}
