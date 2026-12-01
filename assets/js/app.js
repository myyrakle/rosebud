// rosebud 화면 동작. 화면은 서버가 그리고(htmx), 여기에는 htmx 가 못 하는 작은 동작만 둔다:
// 테마, 사이드바, 확인 창, 모달, 알림(되돌리기 포함), 변경 후 새로고침, 복사, 메뉴 닫기.
;(function () {
  'use strict'
  var $ = function (sel, root) { return (root || document).querySelector(sel) }

  // ---------- 아이콘 (서버 아이콘과 같은 모양) ----------
  var ICON = {
    ok: '<svg class="icon" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/></svg>',
    bad: '<svg class="icon" viewBox="0 0 24 24"><path d="M2.586 16.726A2 2 0 0 1 2 15.312V8.688a2 2 0 0 1 .586-1.414l4.688-4.688A2 2 0 0 1 8.688 2h6.624a2 2 0 0 1 1.414.586l4.688 4.688A2 2 0 0 1 22 8.688v6.624a2 2 0 0 1-.586 1.414l-4.688 4.688a2 2 0 0 1-1.414.586H8.688a2 2 0 0 1-1.414-.586z"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/></svg>',
  }

  // ---------- 테마 ----------
  function applyTheme(t) {
    try { localStorage.setItem('theme', t) } catch (e) {}
    var dark = t === 'dark' || (t === 'system' && matchMedia('(prefers-color-scheme: dark)').matches)
    document.documentElement.classList.toggle('dark', dark)
    document.documentElement.dataset.theme = t
    document.querySelectorAll('[data-theme-set]').forEach(function (b) {
      b.setAttribute('aria-checked', String(b.dataset.themeSet === t))
    })
  }
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', function () {
    applyTheme(document.documentElement.dataset.theme || 'system')
  })

  // ---------- 알림 ----------
  function toast(o) {
    var box = $('#toasts')
    if (!box) return
    var el = document.createElement('div')
    el.className = 'toast ' + (o.kind || 'ok')
    el.setAttribute('role', o.kind === 'bad' ? 'alert' : 'status')
    var text = document.createElement('div')
    text.className = 'min-w-0'
    var msg = document.createElement('div')
    msg.className = 'font-medium'
    msg.textContent = o.msg || ''
    text.appendChild(msg)
    if (o.desc) {
      var d = document.createElement('div')
      d.className = 'desc'
      d.textContent = o.desc
      text.appendChild(d)
    }
    el.innerHTML = ICON[o.kind === 'bad' ? 'bad' : 'ok']
    el.appendChild(text)
    if (o.undo) {
      var b = document.createElement('button')
      b.className = 'btn outline sm'
      b.type = 'button'
      b.textContent = '되돌리기'
      b.addEventListener('click', function () {
        el.remove()
        htmx.ajax('POST', '/changes/undo', { values: { id: o.undo }, swap: 'none', source: document.body })
      })
      el.appendChild(b)
    }
    box.appendChild(el)
    setTimeout(function () { el.remove() }, o.undo ? 8000 : o.kind === 'bad' ? 7000 : 3500)
  }
  window.rosebudToast = toast

  // 서버가 HX-Trigger 로 보내는 이벤트
  document.body.addEventListener('toast', function (e) { toast(e.detail || {}) })
  document.body.addEventListener('changed', refreshContent)
  document.body.addEventListener('closeModal', closeModal)

  // 변경 후 지금 페이지를 다시 그린다. 사이드바(장비 이름 등)도 같이 바뀌도록 .shell 전체를 바꾼다.
  function refreshContent() {
    if (!$('.shell')) return
    htmx.ajax('GET', location.pathname + location.search, { target: '.shell', select: '.shell', swap: 'outerHTML' })
  }

  // ---------- 모달 ----------
  function closeModal() {
    var d = $('#modal dialog')
    if (d) d.close()
  }
  document.body.addEventListener('htmx:afterSwap', function (e) {
    if (e.detail.target && e.detail.target.id === 'modal') {
      var d = $('#modal dialog')
      if (d) {
        d.addEventListener('close', function () { d.remove() })
        d.showModal()
        var f = d.querySelector('[autofocus], input:not([type=hidden]), select, textarea')
        if (f) f.focus()
      }
    }
  })

  // ---------- 확인 창 (hx-confirm) ----------
  // 추가 속성: data-confirm-message, data-confirm-ok, data-danger, data-typed(이 문구를 입력해야 확인)
  document.body.addEventListener('htmx:confirm', function (e) {
    var elt = e.detail.elt
    if (!elt.hasAttribute('hx-confirm')) return
    e.preventDefault()
    var d = $('#confirm')
    $('#confirm-title', d).textContent = e.detail.question
    var msg = elt.getAttribute('data-confirm-message') || ''
    $('#confirm-message', d).textContent = msg
    $('#confirm-message', d).hidden = !msg
    var ok = $('#confirm-ok', d)
    ok.textContent = elt.getAttribute('data-confirm-ok') || '확인'
    ok.className = 'btn ' + (elt.hasAttribute('data-danger') ? 'danger' : '')
    var typed = elt.getAttribute('data-typed')
    var typedBox = $('#confirm-typed', d)
    var typedInput = $('input', typedBox)
    typedBox.hidden = !typed
    typedInput.value = ''
    $('#confirm-typed-label', d).textContent = typed ? '“' + typed + '” 입력' : ''
    ok.disabled = !!typed
    typedInput.oninput = function () { ok.disabled = typedInput.value.trim() !== typed }
    var confirmed = false
    ok.onclick = function () { confirmed = true; d.close(); e.detail.issueRequest(true) }
    // 스위치(체크박스)는 누르는 순간 바뀌므로, 취소하면 원래대로 돌린다.
    d.addEventListener('close', function () {
      if (!confirmed && elt.type === 'checkbox') elt.checked = !elt.checked
    }, { once: true })
    d.showModal()
    if (typed) typedInput.focus()
  })

  // ---------- 오류 ----------
  document.body.addEventListener('htmx:responseError', function (e) {
    var xhr = e.detail.xhr
    var text = (xhr.responseText || '').replace(/<[^>]*>/g, '').trim().slice(0, 300)
    toast({ kind: 'bad', msg: '요청 실패 (' + xhr.status + ')', desc: text })
  })
  document.body.addEventListener('htmx:sendError', function () {
    toast({ kind: 'bad', msg: 'rosebud 서버에 연결할 수 없습니다' })
  })

  // ---------- 클릭 위임 ----------
  document.addEventListener('click', function (e) {
    var t = e.target.closest('[data-theme-set]')
    if (t) return applyTheme(t.dataset.themeSet)
    t = e.target.closest('[data-sidebar-toggle]')
    if (t) return $('.sidebar').classList.toggle('open')
    t = e.target.closest('[data-close]')
    if (t) { var dlg = t.closest('dialog'); if (dlg) dlg.close(); return }
    t = e.target.closest('[data-download]')
    if (t) {
      // 화면에 있는 텍스트로 브라우저가 바로 파일을 만든다(서버에 다시 요청하지 않는다).
      var node = $(t.dataset.download)
      var url = URL.createObjectURL(new Blob([node.value || node.textContent], { type: 'text/plain;charset=utf-8' }))
      var a = document.createElement('a')
      a.href = url
      a.download = t.dataset.filename || 'download.txt'
      document.body.appendChild(a)
      a.click()
      a.remove()
      setTimeout(function () { URL.revokeObjectURL(url) }, 1000)
      return
    }
    t = e.target.closest('[data-copy]')
    if (t) {
      var src = t.dataset.copy.charAt(0) === '#' ? ($(t.dataset.copy).value || $(t.dataset.copy).textContent) : t.dataset.copy
      navigator.clipboard.writeText(src).then(function () { toast({ msg: '복사됨' }) }, function () { toast({ kind: 'bad', msg: '복사하지 못했습니다' }) })
      return
    }
    // 열린 메뉴: 항목을 누르거나 바깥을 누르면 닫는다.
    document.querySelectorAll('details.menu[open]').forEach(function (m) {
      if (!m.contains(e.target) || e.target.closest('.menu-items > *')) m.removeAttribute('open')
    })
  })
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape') document.querySelectorAll('details.menu[open]').forEach(function (m) { m.removeAttribute('open') })
  })
  // <time data-local="..."> 를 브라우저 시간대로 표시한다(서버는 UTC 만 안다).
  function localTimes(root) {
    ;(root || document).querySelectorAll('time[data-local]').forEach(function (el) {
      var d = new Date(el.getAttribute('datetime'))
      if (isNaN(d)) return
      el.textContent = d.toLocaleString('ko-KR', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false })
    })
  }
  localTimes()

  // ---------- 화면 이동 ----------
  // 라우터 응답을 기다리는 동안 멈춘 것처럼 보이지 않도록, 링크를 누르는 즉시
  // 메뉴(탭) 선택을 옮기고 본문 자리에 스피너를 띄운다. 실패하면 원래대로 돌린다.
  var pending = null
  // 사이드바는 aria-current="page", 탭은 aria-selected="true" 로 선택을 표시한다.
  function mark(el, on) {
    if (el.classList.contains('nav-item')) on ? el.setAttribute('aria-current', 'page') : el.removeAttribute('aria-current')
    else el.setAttribute('aria-selected', String(on))
  }
  document.body.addEventListener('htmx:beforeRequest', function (e) {
    var a = e.detail.elt
    var content = $('#content')
    if (!e.detail.boosted || a.tagName !== 'A' || !content) return
    var group = a.closest('.sidebar-nav, .tabs')
    var prev = group && group.querySelector('[aria-current=page], [aria-selected=true]')
    if (group && prev !== a) {
      if (prev) mark(prev, false)
      mark(a, true)
    }
    content.classList.add('busy')
    // 응답 전에 다른 링크를 또 누르면 앞 요청은 취소된다(hx-sync). 되돌릴 곳은 처음 선택이다.
    if (pending && pending.group === group) prev = pending.prev
    pending = { a: a, group: group, prev: group ? prev : a }
  })
  document.body.addEventListener('htmx:afterRequest', function (e) {
    if (!pending || e.detail.elt !== pending.a) return
    var p = pending
    pending = null
    if (e.detail.successful) return
    var content = $('#content')
    if (content) content.classList.remove('busy')
    if (p.prev !== p.a) {
      mark(p.a, false)
      if (p.prev) mark(p.prev, true)
    }
  })

  // 화면 이동 뒤 모바일 사이드바를 닫는다.
  document.body.addEventListener('htmx:afterSettle', function (e) {
    localTimes(e.target)
    var s = $('.sidebar')
    if (s && e.detail.boosted) s.classList.remove('open')
    applyTheme(document.documentElement.dataset.theme || 'system')
  })

  // 입력 후보(datalist)를 고르면 비어 있는 다른 칸을 채운다(data-fill).
  document.addEventListener('input', function (e) {
    var input = e.target
    if (!input.list) return
    var opt = Array.prototype.find.call(input.list.options, function (o) { return o.value === input.value })
    if (!opt || !opt.dataset.fill) return
    var fill = JSON.parse(opt.dataset.fill)
    Object.keys(fill).forEach(function (k) {
      var f = input.form && input.form.elements[k]
      if (f && !f.value.trim()) f.value = fill[k]
    })
  })

  applyTheme(document.documentElement.dataset.theme || 'system')
})()
