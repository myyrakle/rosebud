// 첫 화면이 그려지기 전에 테마를 적용한다(깜빡임 방지). CSP 때문에 인라인 대신 파일로 둔다.
;(function () {
  var t = 'system'
  try { t = localStorage.getItem('theme') || 'system' } catch (e) {}
  var dark = t === 'dark' || (t === 'system' && matchMedia('(prefers-color-scheme: dark)').matches)
  document.documentElement.classList.toggle('dark', dark)
  document.documentElement.dataset.theme = t
})()
