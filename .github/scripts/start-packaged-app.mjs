// Starts the packaged application, waits for the report of its page and fails
// when something in that report is wrong.
//
//   node .github/scripts/start-packaged-app.mjs <build report of "gouri build --json">
import { spawn } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'

const { binaryPath } = JSON.parse(readFileSync(process.argv[2], 'utf8'))
const wait = (ms) => new Promise((done) => setTimeout(done, ms))

const reportFile = join(mkdtempSync(join(tmpdir(), 'cc-switch-')), 'report.json')
const app = spawn(binaryPath, [], {
  cwd: dirname(binaryPath),
  stdio: 'inherit',
  env: { ...process.env, GOURI_CUJ_PROBE_OUT: reportFile }
})

let report
for (let i = 0; i < 120 && !report && app.exitCode === null; i++) {
  await wait(1000)
  if (existsSync(reportFile)) {
    try {
      report = JSON.parse(readFileSync(reportFile, 'utf8'))
    } catch {
      // The file is still being written.
    }
  }
}
app.kill()
if (!report) {
  console.error('the page sent no report')
  process.exit(1)
}

const tabs = report.visitedTabs ?? []
const checks = {
  'the page is shown': report.textLen > 0 && report.visibleButtons?.length > 0,
  'the tabs are opened': tabs.length >= 5 && tabs.every((tab) => tab.textLen > 0),
  'all pictures are loaded': report.brokenImages === 0 && tabs.every((tab) => tab.brokenImages === 0),
  'no error in the page': report.uncaughtJsErrors === 0 && report.consoleErrors === 0,
  'no error message is shown': tabs.every((tab) => tab.errorBoundaries === 0 && tab.errorToasts === 0)
}

const wrong = Object.entries(checks).filter(([, ok]) => !ok).map(([name]) => name)
console.log(JSON.stringify(report, null, 2))
for (const name of Object.keys(checks)) console.log(`${wrong.includes(name) ? 'WRONG' : 'ok   '} ${name}`)
process.exit(wrong.length ? 1 : 0)
