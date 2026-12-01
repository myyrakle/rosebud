// src/ui/icons.rs 를 만든다. 개발할 때만 쓰는 스크립트: lucide-react 패키지가 있는 곳에서
//   node scripts/gen-icons.js <lucide-react 경로>
// 결과 파일은 커밋하고, 실행 중에는 아무것도 내려받지 않는다.
const fs = require('fs')
const path = require('path')
const dir = path.join(process.argv[2] || 'node_modules/lucide-react', 'dist/esm/icons')
const NAMES = `activity archive arrow-down arrow-left-right arrow-right arrow-right-left arrow-up ban book-marked box boxes cable
calendar-clock check chevron-down chevron-right chevron-up chevrons-up circle-check circle-dot circle-question-mark circle-x clock cloud
combine copy corner-down-right cpu download ethernet-port file-archive file-code-2 file-down file-text gauge git-branch globe
hard-drive history info key-round laptop layers layout-dashboard list-checks list-tree loader-circle lock-keyhole log-out map-pin
memory-stick menu monitor monitor-cog moon ellipsis network octagon-x package panel-left pencil pin plug plus power printer radar
route router rows-3 search server settings-2 shield shield-alert shield-check shuffle sliders-horizontal smartphone sun
table-properties tablet tag thermometer timer trash-2 triangle-alert tv undo-2 upload user users waypoints wifi wrench x zap`.split(/\s+/)
let out = `// lucide 아이콘(ISC, assets/vendor/LICENSE-lucide.txt)의 SVG 본문. scripts/gen-icons.js 로 만든 파일이라 직접 고치지 않는다.

/// kebab-case 이름의 아이콘 SVG 본문(<svg> 안쪽)을 돌려준다.
pub fn body(name: &str) -> Option<&'static str> {
    Some(match name {
`
const { pathToFileURL } = require('url')
;(async () => {
  for (const n of NAMES) {
    // 이름이 바뀐 아이콘은 새 파일을 다시 내보내므로 __iconData 를 따라간다.
    let mod = await import(pathToFileURL(path.join(dir, `${n}.mjs`)).href)
    let data = mod.__iconData
    if (!data) {
      const src = fs.readFileSync(path.join(dir, `${n}.mjs`), 'utf8').match(/from '\.\/(.+?)'/)[1]
      data = (await import(pathToFileURL(path.join(dir, src)).href)).__iconData
    }
    const svg = data.node
      .map(([tag, attrs]) => `<${tag} ${Object.entries(attrs).filter(([k]) => k !== 'key').map(([k, v]) => `${k}="${v}"`).join(' ')}/>`)
      .join('')
    out += `        "${n}" => r#"${svg}"#,\n`
  }
out += `        _ => return None,\n    })\n}\n`
fs.writeFileSync(path.join(__dirname, '../src/ui/icons.rs'), out)
console.log(`${NAMES.length} icons`)
})()
