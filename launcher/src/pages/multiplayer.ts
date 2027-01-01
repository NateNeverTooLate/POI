import { flashCopied, setNotice } from '../feedback'
import { t } from '../i18n'
import { el, tx } from '../render'
import { state } from '../state'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'
import './multiplayer.css'

type Tailscale = { installed: boolean; running: boolean; state: string; ip4: string | null; name: string | null }
type MpInfo = {
  supported: boolean
  serverDir: string
  serverInstalled: boolean
  running: boolean
  pid: number | null
  uptimeSecs: number | null
  lastExit: string | null
  lanIp: string | null
  tailscale: Tailscale
  defaultPort: number
}
type ClientStatus = { dir: string; installed: boolean }
type LogChunk = { lines: string[]; next: number; running: boolean }
type Favorite = { name: string; address: string }

const FORM_KEY = 'poi.mp.form'
const FAVORITES_KEY = 'poi.mp.favorites'

const defaults = {
  name: 'My POI server',
  who: 'friends',
  maxPlayers: 16,
  port: 30120,
  openPort: true,
  introduce: false,
  time: '12:00',
  emptyWorld: false,
  noWanted: false,
  noCops: false,
  noAmbient: false,
  firstJoin: false,
  traffic: 0.6,
  people: 1,
  anticheat: 'off',
}
type Form = typeof defaults

let info: MpInfo | undefined
let client: ClientStatus | undefined
let busy = ''
let form: Form = loadForm()
let favorites: Favorite[] = loadFavorites()
let joinAddress = ''
let logLines: string[] = []
let logNext = 0
let timer: number | undefined
let wired = false

function loadForm(): Form {
  try {
    const saved = JSON.parse(localStorage.getItem(FORM_KEY) ?? '{}') as Partial<Form>
    return { ...defaults, ...saved }
  } catch {
    return { ...defaults }
  }
}

function saveForm(): void {
  try { localStorage.setItem(FORM_KEY, JSON.stringify(form)) } catch { /* session only */ }
}

function loadFavorites(): Favorite[] {
  try {
    const list = JSON.parse(localStorage.getItem(FAVORITES_KEY) ?? '[]') as Favorite[]
    return Array.isArray(list) ? list.filter(f => typeof f.name === 'string' && typeof f.address === 'string').slice(0, 50) : []
  } catch {
    return []
  }
}

function saveFavorites(): void {
  try { localStorage.setItem(FAVORITES_KEY, JSON.stringify(favorites)) } catch { /* session only */ }
}

function redraw(): void {
  if (state.tab === 'Multiplayer') views.renderPane()
}

function typing(): boolean {
  const active = document.activeElement
  return !!active && !!document.querySelector('.mp')?.contains(active) && /^(INPUT|SELECT|TEXTAREA)$/.test(active.tagName)
}

// ---- data -----------------------------------------------------------------------

async function refreshInfo(): Promise<void> {
  try {
    const next = await invoke<MpInfo>('mp_info')
    const changed = !info || info.running !== next.running || info.serverInstalled !== next.serverInstalled
      || info.tailscale.running !== next.tailscale.running || info.lanIp !== next.lanIp
    info = next
    if (changed && !typing()) redraw()
  } catch (error) {
    if (state.tab === 'Multiplayer') setNotice(error, true)
  }
}

async function refreshClient(): Promise<void> {
  try {
    client = await invoke<ClientStatus>('mp_client_status', { config: state.config })
    redraw()
  } catch {
    client = undefined
    redraw()
  }
}

async function pollLog(): Promise<void> {
  try {
    const chunk = await invoke<LogChunk>('mp_log', { since: logNext })
    if (chunk.next < logNext) logLines = []
    logNext = chunk.next
    if (chunk.lines.length) {
      logLines = logLines.concat(chunk.lines).slice(-600)
      const box = el('mp-log')
      if (box) {
        const stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 24
        box.textContent = logLines.join('\n')
        if (stick) box.scrollTop = box.scrollHeight
      }
    }
  } catch { /* the page keeps its last output */ }
}

function ensureTimer(): void {
  if (timer !== undefined) return
  let tick = 0
  timer = window.setInterval(() => {
    if (state.tab !== 'Multiplayer') {
      window.clearInterval(timer)
      timer = undefined
      return
    }
    tick += 1
    void pollLog()
    if (tick % 4 === 0) void refreshInfo()
  }, 1500)
}

export function refreshMultiplayer(): void {
  void refreshInfo()
  void refreshClient()
  void pollLog()
  ensureTimer()
}

// ---- actions --------------------------------------------------------------------

async function run(name: string, task: () => Promise<unknown>, done: string): Promise<void> {
  if (busy) return
  busy = name
  redraw()
  try {
    await task()
    setNotice(done, false)
  } catch (error) {
    setNotice(error, true)
  } finally {
    busy = ''
    await Promise.all([refreshInfo(), refreshClient()])
    redraw()
  }
}

async function copy(button: HTMLButtonElement | undefined, text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    if (button) flashCopied(button, 1400)
  } catch {
    setNotice(t('Could not copy. Select the text and copy it by hand.'), true)
  }
}

async function onClick(event: MouseEvent): Promise<void> {
  const target = (event.target as HTMLElement | null)?.closest<HTMLElement>('[data-mp]')
  if (!target || state.tab !== 'Multiplayer') return
  const button = target instanceof HTMLButtonElement ? target : undefined
  switch (target.dataset.mp) {
    case 'install-server':
      await run('server', () => invoke('mp_install_server'), t('The server is installed.'))
      break
    case 'install-client':
      await run('client', () => invoke('mp_install_client', { config: state.config }), t('The multiplayer client is installed. Start the game and press F8.'))
      break
    case 'remove-client':
      await run('client', () => invoke('mp_remove_client', { config: state.config }), t('The multiplayer client was removed.'))
      break
    case 'start':
      await run('start', () => invoke('mp_start', { options: form }), t('The server is starting.'))
      void pollLog()
      // Friends and Everyone servers print an invite a few seconds after they start.
      if (form.who !== 'home') window.setTimeout(() => { void invoke('mp_send', { command: 'invite' }).catch(() => undefined) }, 6000)
      break
    case 'stop':
      await run('stop', () => invoke('mp_stop'), t('The server was stopped.'))
      void pollLog()
      break
    case 'send': {
      const input = el<HTMLInputElement>('mp-cmd')
      const command = input?.value.trim() ?? ''
      if (!command) break
      try { await invoke('mp_send', { command }); if (input) input.value = '' } catch (error) { setNotice(error, true) }
      window.setTimeout(() => void pollLog(), 400)
      break
    }
    case 'cmd':
      try { await invoke('mp_send', { command: target.dataset.cmd ?? '' }) } catch (error) { setNotice(error, true) }
      window.setTimeout(() => void pollLog(), 400)
      break
    case 'copy':
      await copy(button, target.dataset.text ?? '')
      break
    case 'save-favorite': {
      const address = cleanJoin(joinAddress)
      if (!address) break
      if (!favorites.some(f => f.address === address)) {
        favorites = [{ name: address.length > 28 ? address.slice(0, 28) + '…' : address, address }, ...favorites].slice(0, 50)
        saveFavorites()
      }
      redraw()
      break
    }
    case 'use-favorite':
      joinAddress = target.dataset.address ?? ''
      redraw()
      break
    case 'remove-favorite':
      favorites = favorites.filter(f => f.address !== target.dataset.address)
      saveFavorites()
      redraw()
      break
    case 'reset-form':
      form = { ...defaults }
      saveForm()
      redraw()
      break
  }
}

function onInput(event: Event): void {
  const input = event.target as HTMLInputElement | HTMLSelectElement | null
  if (!input || state.tab !== 'Multiplayer') return
  if (input.id === 'mp-join') {
    joinAddress = input.value
    const out = document.getElementById('mp-join-cmd')
    const copyButton = document.querySelector<HTMLElement>('[data-mp="copy"][data-for="join"]')
    const cleaned = cleanJoin(joinAddress)
    const command = cleaned ? `connect ${cleaned}` : ''
    if (out) out.textContent = command || t('Type an address or invite code above.')
    if (copyButton) copyButton.dataset.text = command
    return
  }
  const key = input.dataset.mpf as keyof Form | undefined
  if (!key) return
  const current = form[key]
  if (typeof current === 'boolean') (form as Record<string, unknown>)[key] = (input as HTMLInputElement).checked
  else if (typeof current === 'number') {
    const value = Number(input.value)
    if (Number.isFinite(value)) (form as Record<string, unknown>)[key] = value
  } else (form as Record<string, unknown>)[key] = input.value
  saveForm()
  const label = document.getElementById('mp-' + key + '-value')
  if (label) label.textContent = input.value
}

function wire(): void {
  if (wired) return
  wired = true
  document.addEventListener('click', event => { void onClick(event) })
  document.addEventListener('input', onInput)
  document.addEventListener('change', onInput)
}

// ---- views ----------------------------------------------------------------------

function uptime(seconds: number | null): string {
  if (seconds === null) return ''
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  return h ? `${h} h ${m} min` : `${m} min`
}

/** Accept whatever was pasted: "connect CODE", "/connect CODE" or just the address or code. */
function cleanJoin(text: string): string {
  return text.trim().replace(/^\/?connect\s+/i, '').trim()
}

/** The newest invite the server printed, for example the CODE in "connect CODE". */
function inviteFromLog(): string | undefined {
  for (let i = logLines.length - 1; i >= 0; i--) {
    const match = /\bconnect\s+([A-Za-z0-9][A-Za-z0-9:._-]{3,})/i.exec(logLines[i])
    if (match) return match[1]
  }
  return undefined
}

function inviteMessage(target: string): string {
  return t('Join my server "{0}": open the game with the multiplayer client, press F9 and type: connect {1}', form.name, target)
}

function copyButton(text: string, label = 'Copy', extra = ''): string {
  return `<button type="button" class="btn sm" data-mp="copy" data-text="${esc(text)}" ${extra}>${tx(label)}</button>`
}

function joinView(): string {
  const cleaned = cleanJoin(joinAddress)
  const command = cleaned ? `connect ${cleaned}` : ''
  const installed = client?.installed === true
  return `
    <section class="card mp-card">
      <h2>${tx('Play online')}</h2>
      ${installed
        ? `<p class="ok-text">${tx('The multiplayer client is installed.')}</p>
           <ol class="mp-steps">
             <li>${tx('Start the game from POI as usual.')}</li>
             <li>${tx('In game, press F8. Servers on your network and public servers are listed there.')}</li>
             <li>${tx('For a friend’s private server, press F9 and paste the connect command below.')}</li>
           </ol>
           <button type="button" class="btn sm" data-mp="remove-client"${busy ? ' disabled' : ''}>${tx('Remove the client')}</button>`
        : `<p>${tx('The multiplayer client is a mod that adds online play to the game. POI downloads two files from the project’s own site and checks each against a fixed checksum before using them. Close the game first.')}</p>
           <p class="mp-note">${tx('The client updates itself from the project’s signed releases and can switch to the build a server uses. POI turns its usage counting off.')}</p>
           <button type="button" class="btn primary" data-mp="install-client"${busy || !state.config.paths.larpExe ? ' disabled' : ''}>${busy === 'client' ? tx('Installing…') : tx('Install the multiplayer client')}</button>
           ${state.config.paths.larpExe ? '' : `<p class="mp-note">${tx('Choose the POI core first (Settings → Launcher → Folders).')}</p>`}`}
    </section>
    <section class="card mp-card">
      <h2>${tx('Join a server')}</h2>
      <label class="mp-field"><span>${tx('Address or invite code')}</span>
        <input id="mp-join" type="text" value="${esc(joinAddress)}" placeholder="100.64.0.5:30120" spellcheck="false" autocomplete="off"></label>
      <p>${tx('Paste this into the game console (F9):')}</p>
      <div class="mp-cmd"><code id="mp-join-cmd">${esc(command || t('Type an address or invite code above.'))}</code>
        <button type="button" class="btn sm" data-mp="copy" data-for="join" data-text="${esc(command)}">${tx('Copy')}</button>
        <button type="button" class="btn sm" data-mp="save-favorite">${tx('Save')}</button></div>
      ${favorites.length ? `<h3>${tx('Saved servers')}</h3><ul class="mp-list">${favorites.map(f => `
        <li><span>${esc(f.name)}</span>
          <button type="button" class="btn sm" data-mp="use-favorite" data-address="${esc(f.address)}">${tx('Use')}</button>
          ${copyButton(`connect ${f.address}`)}
          <button type="button" class="btn sm" data-mp="remove-favorite" data-address="${esc(f.address)}" aria-label="${tx('Remove')}">×</button></li>`).join('')}</ul>` : ''}
    </section>`
}

function field(label: string, input: string, hint = ''): string {
  return `<label class="mp-field"><span>${tx(label)}</span>${input}${hint ? `<small>${tx(hint)}</small>` : ''}</label>`
}

function check(key: keyof Form, label: string, hint = ''): string {
  return `<label class="mp-check"><input type="checkbox" data-mpf="${key}"${form[key] ? ' checked' : ''}${info?.running ? ' disabled' : ''}>
    <span>${tx(label)}${hint ? `<small>${tx(hint)}</small>` : ''}</span></label>`
}

function option(value: string, label: string, current: string): string {
  return `<option value="${value}"${value === current ? ' selected' : ''}>${tx(label)}</option>`
}

function step(done: boolean, label: string, hint = ''): string {
  return `<li class="mp-step ${done ? 'done' : ''}"><span class="mp-tick" aria-hidden="true">${done ? '✓' : '○'}</span><span>${tx(label)}${hint ? `<small>${tx(hint)}</small>` : ''}</span></li>`
}

function checklist(running: boolean): string {
  const invite = inviteFromLog()
  return `<section class="card mp-card"><h2>${tx('Quick start')}</h2><ol class="mp-checklist">
    ${step(!!info?.serverInstalled, 'Install the server', 'One time. Needs no game files.')}
    ${step(client?.installed === true, 'Install the multiplayer client', 'On the Join tab. Everyone who plays needs it, including you.')}
    ${step(running, 'Start the server', 'Choose who can join below.')}
    ${step(!!invite || (running && form.who === 'home'), 'Share your invite', form.who === 'home' ? 'People on your network find the server under F8.' : 'Press Invite code, then copy the invite message.')}
  </ol></section>`
}

function inviteCard(running: boolean): string {
  if (!running) return ''
  const invite = inviteFromLog()
  const ts = info?.tailscale
  const tsTarget = ts?.running && ts.ip4 ? `${ts.ip4}:${form.port}` : ''
  const lan = info?.lanIp ? `${info.lanIp}:${form.port}` : ''
  const primary = invite ?? tsTarget ?? lan
  return `<section class="card mp-card"><h2>${tx('Invite friends')}</h2>
    ${form.who === 'home'
      ? `<p>${tx('Only people on your network can join. They find “{0}” under F8 in the game.', form.name)}</p>`
      : invite
        ? `<p>${tx('Friends press F9 in the game and type:')}</p><div class="mp-cmd"><code>connect ${esc(invite)}</code>${copyButton('connect ' + invite)}</div>`
        : `<p>${tx('Press Invite code in the console below. The code appears here when the server prints it.')}</p>`}
    ${tsTarget ? `<p class="mp-note">${tx('Friends on your Tailscale network can also use: connect {0}', tsTarget)} ${copyButton('connect ' + tsTarget)}</p>` : ''}
    ${lan ? `<p class="mp-note">${tx('Same home network: connect {0}', lan)} ${copyButton('connect ' + lan)}</p>` : ''}
    ${primary ? `<div class="mp-actions">${copyButton(inviteMessage(primary), 'Copy invite message')}</div>` : ''}
  </section>`
}

function hostView(): string {
  if (!info) return `<section class="card mp-card"><p>${tx('Loading…')}</p></section>`
  if (!info.supported) {
    return `<section class="card mp-card"><p>${tx('Hosting is available on Windows and on Linux with an x86-64 processor.')}</p></section>`
  }
  if (!info.serverInstalled) {
    return `<section class="card mp-card">
      <h2>${tx('Host a server')}</h2>
      <p>${tx('Install the server to host games for your friends. It needs no game files and no graphics card. POI downloads one file from the project’s own site and checks it against a fixed checksum.')}</p>
      <p class="mp-note">${tx('Server folder: {0}', info.serverDir)}</p>
      <button type="button" class="btn primary" data-mp="install-server"${busy ? ' disabled' : ''}>${busy === 'server' ? tx('Installing…') : tx('Install the server')}</button>
    </section>`
  }
  const running = info.running
  const dis = running ? ' disabled' : ''
  return `
    ${checklist(running)}
    ${inviteCard(running)}
    <section class="card mp-card">
      <div class="mp-head">
        <h2>${tx('Your server')}</h2>
        <span class="mp-pill ${running ? 'on' : ''}">${running ? tx('Running') + (info.uptimeSecs !== null ? ' · ' + esc(uptime(info.uptimeSecs)) : '') : tx('Stopped')}</span>
      </div>
      <div class="mp-grid">
        ${field('Server name', `<input type="text" data-mpf="name" maxlength="48" value="${esc(form.name)}"${dis}>`)}
        ${field('Who can join', `<select data-mpf="who"${dis}>
            ${option('home', 'People on my network only', form.who)}
            ${option('friends', 'Friends with an invite code', form.who)}
            ${option('everyone', 'Everyone (public server list)', form.who)}</select>`,
          'Friends and Everyone contact FasterMP’s public service so players can find you.')}
        ${field('Players', `<input type="number" data-mpf="maxPlayers" min="1" max="128" value="${form.maxPlayers}"${dis}>`)}
        ${field('Port (UDP)', `<input type="number" data-mpf="port" min="1024" max="65535" value="${form.port}"${dis}>`)}
        ${field('Start time', `<input type="text" data-mpf="time" maxlength="5" value="${esc(form.time)}"${dis}>`)}
        ${field('Anticheat', `<select data-mpf="anticheat"${dis}>
            ${option('off', 'Off', form.anticheat)}${option('log', 'Log only', form.anticheat)}${option('kick', 'Kick', form.anticheat)}</select>`)}
        ${field('Traffic', `<input type="range" data-mpf="traffic" min="0" max="1" step="0.05" value="${form.traffic}"${dis}> <b id="mp-traffic-value">${form.traffic}</b>`)}
        ${field('People', `<input type="range" data-mpf="people" min="0" max="1" step="0.05" value="${form.people}"${dis}> <b id="mp-people-value">${form.people}</b>`)}
      </div>
      <div class="mp-checks">
        ${check('openPort', 'Open the port on my router automatically', 'Asks your router (UPnP). Turn off if you forward the port yourself.')}
        ${check('introduce', 'Help friends behind strict routers connect', 'Uses FasterMP’s public introduction service.')}
        ${check('emptyWorld', 'Empty world')}${check('noAmbient', 'No ambient traffic or people')}
        ${check('noCops', 'No police')}${check('noWanted', 'No wanted level')}${check('firstJoin', 'Show the first-join welcome')}
      </div>
      <div class="mp-actions">
        ${running
          ? `<button type="button" class="btn primary" data-mp="stop"${busy ? ' disabled' : ''}>${tx('Stop server')}</button>`
          : `<button type="button" class="btn primary" data-mp="start"${busy ? ' disabled' : ''}>${tx('Start server')}</button>
             <button type="button" class="btn sm" data-mp="reset-form">${tx('Reset settings')}</button>`}
        <button type="button" class="btn sm" data-mp="install-server"${busy || running ? ' disabled' : ''}>${tx('Reinstall server')}</button>
      </div>
      <p class="mp-note">${tx('Server folder: {0}', info.serverDir)} ${copyButton(info.serverDir)}</p>
    </section>
    <section class="card mp-card">
      <h2>${tx('Console')}</h2>
      <div class="mp-quick">
        ${[['invite', 'Invite code'], ['who', 'Who can join'], ['players', 'Players'], ['world', 'World']].map(([cmd, label]) =>
          `<button type="button" class="btn sm" data-mp="cmd" data-cmd="${cmd}"${running ? '' : ' disabled'}>${tx(label)}</button>`).join('')}
      </div>
      <pre id="mp-log" class="mp-log" tabindex="0">${esc(logLines.join('\n'))}</pre>
      <div class="mp-send"><input id="mp-cmd" type="text" maxlength="200" placeholder="${tx('Type a server command, for example: say hello')}" ${running ? '' : 'disabled'}>
        <button type="button" class="btn sm" data-mp="send"${running ? '' : ' disabled'}>${tx('Send')}</button></div>
      <p class="mp-note">${tx('Friends and Everyone servers show an invite code after you press Invite code. Share the line that starts with “connect”.')}</p>
    </section>`
}

function networkView(): string {
  const port = form.port
  const ts = info?.tailscale
  const lan = info?.lanIp ? `${info.lanIp}:${port}` : ''
  const tsAddress = ts?.running && ts.ip4 ? `${ts.ip4}:${port}` : ''
  return `
    <section class="card mp-card">
      <h2>${tx('How will your friends reach you?')}</h2>
      <p>${tx('Pick the first row that fits. POI never scans ports and never probes other computers: it only reads this PC’s own network settings.')}</p>
      <div class="mp-ways">
        <div class="mp-way"><h3>1 · ${tx('Same home network')}</h3>
          <p>${tx('Nothing to set up. Choose “People on my network only”. The server appears under F8 in the game.')}</p>
          ${lan ? `<p class="mp-note">${tx('This PC’s local address: {0}', lan)} ${copyButton(lan)}</p>` : ''}</div>
        <div class="mp-way"><h3>2 · ${tx('Over the internet with port forwarding')}</h3>
          <p>${tx('Choose “Friends”. Leave “Open the port on my router automatically” on: most routers allow it. If your router does not, forward UDP port {0} to this PC in the router’s settings. Then press Invite code and send your friends the connect line.', port)}</p>
          <p class="mp-note">${tx('Port forwarding cannot work if your internet provider shares one address between customers (CGNAT). A sign: your router shows an internet address that starts with 100.64 to 100.127, or differs from the address a “what is my IP” website shows. Use row 3 then.')}</p></div>
        <div class="mp-way"><h3>3 · ${tx('Tailscale (works behind CGNAT)')}</h3>
          ${!ts || !ts.installed
            ? `<p>${tx('Tailscale makes a private network between you and your friends, with no router settings. Everyone installs the free Tailscale program (tailscale.com/download) and signs in. Then share your machine with them or invite them to your tailnet.')}</p>
               <p class="mp-note">${tx('Tailscale is not installed on this PC.')}</p>`
            : ts.running && tsAddress
              ? `<p>${tx('Tailscale is connected. Friends on your tailnet join with:')}</p>
                 <div class="mp-cmd"><code>connect ${esc(tsAddress)}</code>${copyButton('connect ' + tsAddress)}</div>
                 ${ts.name ? `<p class="mp-note">${tx('Or by name: {0}', `${ts.name}:${port}`)} ${copyButton(`connect ${ts.name}:${port}`)}</p>` : ''}
                 <p class="mp-note">${tx('Choose “People on my network only” or “Friends”. The game connects directly through the tailnet.')}</p>`
              : `<p>${tx('Tailscale is installed but not connected ({0}). Open Tailscale and sign in, then come back.', ts.state || t('unknown'))}</p>`}</div>
        <div class="mp-way"><h3>4 · ${tx('Your own tailnet (Headscale)')}</h3>
          <p>${tx('If you prefer not to use Tailscale’s service, run Headscale, an open-source control server, on a small VPS. Friends use the normal Tailscale program pointed at your server. Row 3 then works the same way. Steps are in docs/MULTIPLAYER.md.')}</p></div>
      </div>
    </section>
    <section class="card mp-card">
      <h2>${tx('What this contacts')}</h2>
      <ul class="mp-plain">
        <li>${tx('Installing downloads files from fastermp.app only, over HTTPS, and checks their checksums.')}</li>
        <li>${tx('“People on my network only” contacts nothing on the internet.')}</li>
        <li>${tx('“Friends” and “Everyone” contact FasterMP’s public service so players can find your server. “Everyone” also lists it publicly.')}</li>
        <li>${tx('The port-opening option talks to your router. Turn it off to avoid that.')}</li>
      </ul>
    </section>`
}

function renderMultiplayer(): string {
  const sub = state.subTab || 'Join'
  return `<div class="mp">${sub === 'Host' ? hostView() : sub === 'Network' ? networkView() : joinView()}</div>`
}

const multiplayerPage: Page = {
  render: renderMultiplayer,
  restoreFocus: true,
  mounted: () => {
    wire()
    ensureTimer()
    const box = el('mp-log')
    if (box) box.scrollTop = box.scrollHeight
  },
}

export { multiplayerPage }
