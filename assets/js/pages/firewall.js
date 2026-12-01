// 방화벽: 확인 창에서 취소하면 이미 넘어간 스위치를 원래대로 되돌린다(data-revert).
;(function () {
  if (window.__fwRevert) return
  window.__fwRevert = true
  document.body.addEventListener('htmx:confirm', function (e) {
    var el = e.detail.elt
    if (!el.hasAttribute('data-revert')) return
    var issued = false
    var issue = e.detail.issueRequest
    e.detail.issueRequest = function (skip) { issued = true; return issue(skip) }
    document.getElementById('confirm').addEventListener('close', function () {
      if (!issued) el.checked = !el.checked
    }, { once: true })
  })
})()
