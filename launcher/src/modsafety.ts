import { t } from './i18n'
import { esc } from './ui'

export type Finding = { level: 'info' | 'warn' | 'danger'; text: string }
export type Verdict = 'verified' | 'clean' | 'review' | 'danger' | 'unreadable'
export type Report = { path: string; name: string; sha256: string; size: number; verdict: Verdict; findings: Finding[] }
export type Antivirus = { status: 'clean' | 'threat' | 'unavailable'; engine: string; detail: string }
export type InstallOutcome = { installed: string[]; reports: Report[]; ignored: string[]; blocked: boolean; needsConfirmation: boolean }

/** Everything the Mods page remembers about safety checks. Nothing here is saved to disk. */
export const safety = {
  reports: new Map<string, Report>(),
  antivirus: undefined as Antivirus | undefined,
  busy: '' as '' | 'scan' | 'antivirus',
  lastInstall: undefined as InstallOutcome | undefined,
}

function verdictText(verdict: Verdict): string {
  switch (verdict) {
    case 'verified': return t('Verified official file')
    case 'clean': return t('No warning signs')
    case 'review': return t('Check before using')
    case 'danger': return t('Dangerous')
    default: return t('Could not read')
  }
}

/** A short label for a mod row. Empty until the file has been scanned. */
export function modBadge(path: string): string {
  const report = safety.reports.get(path)
  return report ? verdictText(report.verdict) : ''
}

export function findingsHtml(findings: Finding[]): string {
  const shown = findings.filter(f => f.level !== 'info' || findings.length === 1)
  const list = shown.length ? shown : findings
  return `<ul class="ms-findings">${list.map(f => `<li class="ms-${f.level}">${esc(f.text)}</li>`).join('')}</ul>`
}

function reportRow(report: Report, locked: boolean): string {
  const open = report.verdict === 'review' || report.verdict === 'danger' ? ' open' : ''
  return `<details class="ms-item ms-v-${report.verdict}"${open}>
    <summary><span class="ms-name"><bdi>${esc(report.name)}</bdi></span><span class="ms-pill">${esc(verdictText(report.verdict))}</span></summary>
    ${findingsHtml(report.findings)}
    <div class="ms-actions">
      <button type="button" class="btn sm" data-action="mods-scan-one" data-path="${esc(report.path)}"${safety.busy ? ' disabled' : ''}>${esc(t('Scan again'))}</button>
      <button type="button" class="btn sm" data-action="mods-antivirus-one" data-path="${esc(report.path)}"${safety.busy ? ' disabled' : ''}>${esc(t('Antivirus check'))}</button>
      <button type="button" class="btn sm" data-action="mods-quarantine" data-path="${esc(report.path)}"${locked ? ' disabled' : ''}>${esc(t('Quarantine'))}</button>
      <button type="button" class="btn sm" data-action="mods-remove" data-path="${esc(report.path)}"${locked ? ' disabled' : ''}>${esc(t('Remove'))}</button>
    </div>
  </details>`
}

export function antivirusLine(): string {
  const av = safety.antivirus
  if (!av) return ''
  const text = av.status === 'clean' ? t('{0}: no threats found.', av.engine)
    : av.status === 'threat' ? t('{0} found a threat. Quarantine the mod.', av.engine)
    : t('Antivirus check unavailable. {0}', av.detail)
  return `<p class="ms-av ms-av-${av.status}" role="status">${esc(text)}</p>`
}

/** The side card of the Mods page: add, scan, and the results for every installed mod. */
export function renderSafetyAside(paths: string[], locked: boolean, hasDefaultFolder: boolean, openButton: string, refreshButton: string): string {
  const reports = paths.map(p => safety.reports.get(p)).filter((r): r is Report => !!r)
  const worst = reports.some(r => r.verdict === 'danger') ? 'danger' : reports.some(r => r.verdict === 'review') ? 'review' : reports.length ? 'clean' : ''
  const summary = !reports.length ? t('Scan your mods to check them.')
    : worst === 'danger' ? t('A mod looks dangerous. Quarantine it.')
    : worst === 'review' ? t('Some mods need a look before you use them.')
    : t('No warning signs found. This is a check, not a guarantee.')
  return `<h2>${esc(t('Mod manager'))}</h2>
    <p>${esc(t('POI looks inside every mod before it is added, and can check installed ones again. Only add mods from people you trust.'))}</p>
    <div class="ms-buttons">
      <button type="button" class="btn primary" data-action="mods-add"${locked || !hasDefaultFolder ? ' disabled' : ''}>${esc(t('Add a mod…'))}</button>
      <button type="button" class="btn" data-action="mods-scan"${safety.busy ? ' disabled' : ''}>${esc(safety.busy === 'scan' ? t('Scanning…') : t('Scan all'))}</button>
      <button type="button" class="btn" data-action="mods-antivirus"${safety.busy ? ' disabled' : ''}>${esc(safety.busy === 'antivirus' ? t('Checking…') : t('Antivirus check'))}</button>
    </div>
    ${hasDefaultFolder ? '' : `<p class="mod-note">${esc(t('Choose the game folder and POI core in Settings → Launcher → Folders to add mods.'))}</p>`}
    <p class="ms-summary ms-s-${worst || 'none'}" role="status">${esc(summary)}</p>
    ${antivirusLine()}
    ${reports.length ? `<div class="ms-list">${reports.map(r => reportRow(r, locked)).join('')}</div>` : ''}
    <div class="ms-buttons">${hasDefaultFolder ? openButton : ''}${refreshButton}</div>
    <p class="mod-note">${esc(t('The antivirus check uses Microsoft Defender on Windows or ClamAV on Linux, if installed. POI never uploads your files.'))}</p>`
}
