import { confirmAction } from '../confirm'
import { setNotice } from '../feedback'
import { t } from '../i18n'
import { type Antivirus, type InstallOutcome, type Report, findingsHtml, modBadge, renderSafetyAside, safety } from '../modsafety'
import { renderMods, type ModChange, type ModList } from '../mods'
import { saveConfig } from '../persistence'
import { el, isBusyProcess } from '../render'
import { state } from '../state'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

function modsLocked(): boolean {
  return state.modsBusy || isBusyProcess() || state.stopping || state.runtimeBusy || state.updateInstalling
}

async function refreshMods(): Promise<void> {
  const id = ++state.modsRequest
  const root = state.config.paths.larpExe
  const extra = state.config.paths.modsDir
  try {
    const next = await invoke<ModList>('list_mods', { config: state.config })
    if (id !== state.modsRequest || root !== state.config.paths.larpExe || extra !== state.config.paths.modsDir) return
    state.mods = next
    if (state.tab === 'Mods') views.renderPane()
    void autoScan()
  } catch (error) {
    if (id === state.modsRequest && state.tab === 'Mods') setNotice(error, true)
  }
}

async function changeMods(action: () => Promise<unknown>): Promise<void> {
  if (modsLocked()) { views.renderPane(); return }
  state.modsBusy = true
  ++state.modsRequest
  const focusId = document.activeElement?.id
  if (state.tab === 'Mods') views.renderPane()
  try {
    await action()
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.modsBusy = false
    state.runtimeAuto?.settled()
    await refreshMods()
    if (state.tab === 'Mods' && focusId && document.activeElement === document.body) el(focusId)?.focus({ preventScroll: true })
  }
}

async function setMod(change: ModChange, enabled: boolean): Promise<void> {
  switch (change.kind) {
    case 'native': {
      const previous = state.config.launch.disableNativeMods
      state.config.launch.disableNativeMods = !enabled
      try { await saveConfig('Native mods') }
      catch (error) { state.config.launch.disableNativeMods = previous; throw error }
      break
    }
    case 'file':
      await invoke('toggle_mod', { config: state.config, path: change.path, enabled })
      break
    case 'vise':
      await invoke('toggle_vise', { config: state.config, enabled })
      break
    case 'plugin':
    case 'script':
      await invoke('toggle_vise_item', { config: state.config, kind: change.kind, name: change.name, enabled })
  }
}

async function chooseModFolder(clear: boolean): Promise<void> {
  const old = state.config.paths.modsDir
  const selected = clear ? '' : await open({ directory: true, multiple: false, defaultPath: old || undefined })
  if (typeof selected !== 'string') return
  state.config.paths.modsDir = selected ? await invoke<string>('check_mods_dir', { config: state.config, path: selected }) : ''
  try { await saveConfig('Extra mods folder') }
  catch (error) { state.config.paths.modsDir = old; throw error }
}

function renderModsPage(): string {
  const locked = modsLocked()
  const paths = (state.mods?.mods ?? []).map(mod => mod.path)
  const hasDefault = !!state.mods?.folders.some(folder => folder.default)
  return renderMods(
    state.mods, state.config.paths.modsDir, state.config.launch.disableNativeMods, locked, modBadge,
    (openButton, refreshButton) => renderSafetyAside(paths, locked, hasDefault, openButton, refreshButton),
  )
}

// ---- safety checks and the mod manager ------------------------------------------

/** Quietly scan any mod that has not been looked at yet. Reading files is fast and local. */
async function autoScan(): Promise<void> {
  const paths = (state.mods?.mods ?? []).map(mod => mod.path)
  if (safety.busy || !paths.length || paths.every(path => safety.reports.has(path))) return
  await scanMods(undefined, true)
}

async function scanMods(path: string | undefined, quiet = false): Promise<void> {
  if (safety.busy) return
  safety.busy = 'scan'
  if (!quiet && state.tab === 'Mods') views.renderPane()
  try {
    const reports = await invoke<Report[]>('mod_scan', { config: state.config, path: path ?? null })
    if (!path) safety.reports.clear()
    for (const report of reports) safety.reports.set(report.path, report)
  } catch (error) {
    if (!quiet) setNotice(error, true)
  } finally {
    safety.busy = ''
    if (state.tab === 'Mods') views.renderPane()
  }
}

async function antivirusCheck(path: string | undefined): Promise<void> {
  if (safety.busy) return
  safety.busy = 'antivirus'
  if (state.tab === 'Mods') views.renderPane()
  try {
    safety.antivirus = await invoke<Antivirus>('mod_antivirus', { config: state.config, path: path ?? null })
  } catch (error) {
    setNotice(error, true)
  } finally {
    safety.busy = ''
    if (state.tab === 'Mods') views.renderPane()
  }
}

function reportsHtml(reports: Report[]): string {
  return reports.map(report => `<p><strong><bdi>${esc(report.name)}</bdi></strong></p>${findingsHtml(report.findings)}`).join('')
}

async function installMod(source: string, allowReview: boolean): Promise<void> {
  const outcome = await invoke<InstallOutcome>('mod_install', { config: state.config, source, allowReview })
  safety.lastInstall = outcome
  if (outcome.blocked) {
    setNotice(t('POI did not install this mod because it looks dangerous. Open the details in the list below or remove the file.'), true)
    for (const report of outcome.reports) safety.reports.set('blocked:' + report.name, report)
    await confirmAction(
      t('This mod looks dangerous'),
      `<p>${esc(t('POI did not install it. Here is why:'))}</p>${reportsHtml(outcome.reports.filter(r => r.verdict === 'danger'))}`,
      t('OK'),
      t('Close'),
    )
    return
  }
  if (outcome.needsConfirmation) {
    const go = await confirmAction(
      t('Check this mod before installing'),
      `<p>${esc(t('POI found things worth a look. Install only if you trust where this mod came from.'))}</p>${reportsHtml(outcome.reports.filter(r => r.verdict === 'review'))}`,
      t('Install anyway'),
    )
    if (go) await installMod(source, true)
    return
  }
  setNotice(
    outcome.ignored.length
      ? t('Installed: {0}. Other files in the zip were skipped because they are not mods. It is active the next time you play.', outcome.installed.join(', '))
      : t('Installed: {0}. It is active the next time you play.', outcome.installed.join(', ')),
    false,
  )
}

async function addMod(): Promise<void> {
  const selected = await open({ multiple: false, directory: false, filters: [{ name: t('Mods'), extensions: ['dll', 'zip'] }] })
  if (typeof selected !== 'string') return
  await changeMods(() => installMod(selected, false))
  safety.reports.clear()
  await autoScan()
}

async function removeOrQuarantine(kind: 'mod_quarantine' | 'mod_remove', path: string): Promise<void> {
  const name = path.split(/[\\/]/).pop() ?? path
  const quarantine = kind === 'mod_quarantine'
  const go = await confirmAction(
    quarantine ? t('Quarantine this mod?') : t('Remove this mod?'),
    `<p>${esc(quarantine ? t('{0} will be moved out of the game’s mod folders and cannot load. POI keeps a copy in its quarantine folder.', name) : t('{0} will be deleted.', name))}</p>`,
    quarantine ? t('Quarantine') : t('Remove'),
  )
  if (!go) return
  await changeMods(() => invoke(kind, { config: state.config, path }))
  safety.reports.delete(path)
}

function wireModKeys(): void {
  for (const row of document.querySelectorAll<HTMLElement>('.mods-page .mod-row')) {
    row.onkeydown = event => {
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight' || event.key === 'Enter') {
        event.preventDefault()
        row.querySelector('input')?.click()
      } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
        event.preventDefault()
        const controls = [...document.querySelectorAll<HTMLInputElement>('.mods-page [data-mod]:enabled')]
        const index = controls.indexOf(event.target as HTMLInputElement)
        controls[(index + (event.key === 'ArrowUp' ? -1 : 1) + controls.length) % controls.length]?.focus()
      }
    }
  }
}

const modsPage: Page = {
  render: renderModsPage, restoreFocus: true, mounted: wireModKeys,
}

async function runModAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  switch (name) {
    case 'mods-refresh':
      await refreshMods()
      break
    case 'mods-open':
      await invoke('open_mods_folder', { config: state.config, kind: triggerBtn?.dataset.folder })
      break
    case 'mods-clear':
    case 'mods-browse':
      await changeMods(() => chooseModFolder(name === 'mods-clear'))
      break
    case 'mods-add':
      await addMod()
      break
    case 'mods-scan':
      await scanMods(undefined)
      break
    case 'mods-scan-one':
      await scanMods(triggerBtn?.dataset.path)
      break
    case 'mods-antivirus':
      await antivirusCheck(undefined)
      break
    case 'mods-antivirus-one':
      await antivirusCheck(triggerBtn?.dataset.path)
      break
    case 'mods-quarantine':
      await removeOrQuarantine('mod_quarantine', triggerBtn?.dataset.path ?? '')
      break
    case 'mods-remove':
      await removeOrQuarantine('mod_remove', triggerBtn?.dataset.path ?? '')
      break
  }
}

export { changeMods, modsPage, refreshMods, runModAction, setMod }
