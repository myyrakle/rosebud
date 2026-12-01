// 고급 설정 편집 창: 바뀐 필드 표시·개수·저장 버튼, 선택지 설명, 기간 해석, 끼워 넣은 필드 정렬, Esc 로 닫기.
// 값 계산·저장은 서버가 한다. 여기서는 화면 표시만 바꾼다.
;(function () {
  'use strict'
  if (window.rosebudRaw) return
  window.rosebudRaw = true
  var UNIT = { w: '주', d: '일', h: '시간', m: '분', s: '초', ms: '밀리초' }
  function durKo(v) {
    if (!/^(\d+(ms|w|d|h|m|s))+$/.test(v)) return ''
    var out = [], re = /(\d+)(ms|w|d|h|m|s)/g, m
    while ((m = re.exec(v))) out.push(m[1] + UNIT[m[2]])
    return out.join(' ')
  }
  function changed(el) {
    if (el.type === 'hidden') return false
    if (el.type === 'checkbox') return el.checked !== el.defaultChecked
    if (el.tagName === 'SELECT') return Array.prototype.some.call(el.options, function (o) { return o.selected !== o.defaultSelected })
    return el.value !== el.defaultValue
  }
  function flagsSummary(box) {
    var all = box.querySelectorAll('input[type=checkbox]')
    var on = Array.prototype.filter.call(all, function (i) { return i.checked })
    var same = Array.prototype.every.call(all, function (i) { return i.checked === i.defaultChecked })
    var body = on.length ? on.map(function (i) { return i.dataset.label + (i.dataset.desc ? ': ' + i.dataset.desc : '') }).join(' / ') : '아무것도 고르지 않으면 상태를 가리지 않음'
    box.querySelector('[data-flags-summary]').textContent = (box.hasAttribute('data-neg') && same ? '반대로 적용(!) · ' : '') + body
  }
  function update(form) {
    if (!form) return
    var isNew = form.hasAttribute('data-new')
    var n = 0
    form.querySelectorAll('.frow[data-key]').forEach(function (row) {
      var c = !isNew && Array.prototype.some.call(row.querySelectorAll('input, select, textarea'), changed)
      row.classList.toggle('changed', c)
      if (c) n++
    })
    if (isNew) return
    var cnt = form.querySelector('[data-dirty-count]')
    if (cnt) { cnt.textContent = n + '개 바뀜'; cnt.hidden = !n }
    form.querySelectorAll('[data-dirty-show]').forEach(function (e) { e.hidden = !n })
    var save = form.querySelector('[data-save]')
    if (save) save.disabled = !n
  }
  function onEdit(e) {
    var t = e.target
    var form = t.closest && t.closest('[data-raw-form]')
    if (!form) return
    if (t.hasAttribute('data-dur')) {
      var out = t.parentNode.querySelector('[data-dur-out]')
      var d = durKo(t.value)
      if (out) out.textContent = d ? '= ' + d : ''
    }
    if (t.hasAttribute('data-enum')) {
      var o = t.options[t.selectedIndex]
      t.parentNode.querySelector('[data-enum-desc]').textContent = (o && o.dataset.desc) || ''
    }
    var fl = t.closest('.flagctl')
    if (fl) flagsSummary(fl)
    update(form)
  }
  document.addEventListener('input', onEdit)
  document.addEventListener('change', onEdit)
  // 끼워 넣은 필드는 묶음 안에서 정렬 순위대로.
  document.body.addEventListener('htmx:afterSettle', function () {
    document.querySelectorAll('[data-raw-form] [id^="fields-"]').forEach(function (box) {
      var rows = Array.prototype.slice.call(box.children)
      rows.sort(function (a, b) { return (+a.dataset.rank || 0) - (+b.dataset.rank || 0) })
      rows.forEach(function (r) { box.appendChild(r) })
    })
    document.querySelectorAll('[data-raw-form]').forEach(update)
  })
  document.addEventListener('keydown', function (e) {
    if (e.key !== 'Escape' || document.querySelector('dialog[open]')) return
    var c = document.querySelector('[data-raw-sheet] [data-sheet-close]')
    if (c) c.click()
  })
})()
