window.va = window.va || function () {
  (window.vaq = window.vaq || []).push(arguments);
};
if (!/^(localhost|127\.0\.0\.1|\[::1\])$/.test(location.hostname)) {
  const s = document.createElement('script');
  s.defer = true;
  s.src = '/_vercel/insights/script.js';
  document.head.append(s);
}
