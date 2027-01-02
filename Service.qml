import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import qs.Commons

// Thin idle supervisor & IPC bridge for the native Rust Wayland screensaver.
// All rendering runs out-of-process in bin/creatures-screensaver (zero load on
// omarchy-shell's main thread).
Item {
  id: root

  property var shell: null

  readonly property string pluginId: "io.github.cengborg.math-menagerie-screensaver"
  readonly property string home: Quickshell.env("HOME")
  readonly property string xdgConfigHome: String(Quickshell.env("XDG_CONFIG_HOME") || "").replace(/\/$/, "")
  readonly property string xdgStateHome: String(Quickshell.env("XDG_STATE_HOME") || "").replace(/\/$/, "")
  readonly property string xdgRuntimeDir: String(Quickshell.env("XDG_RUNTIME_DIR") || "").replace(/\/$/, "")
  readonly property string configDir: (xdgConfigHome.startsWith("/") ? xdgConfigHome : home + "/.config") + "/omarchy"
  readonly property string stateDir: (xdgStateHome.startsWith("/") ? xdgStateHome : home + "/.local/state") + "/omarchy"
  readonly property string shellConfigPath: configDir + "/shell.json"
  readonly property string menuExtPath: configDir + "/extensions/omarchy-menu.jsonc"
  readonly property string stayAwakeDir: stateDir + "/indicators"
  readonly property string togglesDir: stateDir + "/toggles"
  readonly property string idleMarkerPath: stateDir + "/math-menagerie-owned-idle-screensaver"
  readonly property string pluginDir: decodeURIComponent(String(Qt.resolvedUrl(".")).replace(/^file:\/\//, "").replace(/\/$/, ""))
  readonly property string binaryPath: pluginDir + "/bin/creatures-screensaver"
  readonly property string fetchScript: pluginDir + "/fetch-binary.sh"
  readonly property string integrateScript: pluginDir + "/integrate.py"
  readonly property string statusDir: xdgRuntimeDir.startsWith("/") ? xdgRuntimeDir : stateDir
  readonly property string statusPath: statusDir + "/creatures-screensaver.status"
  readonly property int binaryFetchTimeoutMs: 75000

  // Optional user overrides read from this plugin's entry in shell.json.
  property int timeoutSeconds: 150
  property bool hasExplicitTimeout: false
  property int savedIdleScreensaver: 0
  property int cycleSeconds: 28
  property int fps: 20
  property bool hidpi: false
  property bool autoDownload: true
  property bool claimIdleScreensaver: true
  property bool claimMenuButton: true

  readonly property var creatureNames: [
    "Sea Feather",
    "Jellyfish",
    "Shrimp",
    "Scarab",
    "Plume",
    "Ribbon Veil",
    "Manta",
    "Kraken",
    "Ouroboros",
    "Gargoyle",
    "Spine Jelly",
    "Twin Centipedes",
    "Leviathan",
    "Lorenz Butterfly",
    "Anemone",
    "Kelp Leaf"
  ]

  property bool stayAwake: false
  property bool screensaverOff: false
  property bool binaryReady: false
  property bool binaryFetchTimedOut: false
  property bool completed: false
  property string currentCreature: "Sea Feather"
  property string pendingCreature: ""
  property bool launchGraceActive: false

  readonly property bool sessionLocked: !!(shell && shell.sessionLocked)
  readonly property bool active: runner.running

  function clampInt(value, fallback, minVal, maxVal) {
    const n = Number(value)
    if (!isFinite(n)) return fallback
    return Math.min(maxVal, Math.max(minVal, Math.round(n)))
  }

  function applyShellConfig(rawText) {
    const prevClaimIdle = root.claimIdleScreensaver
    const prevClaimMenu = root.claimMenuButton
    let explicitTimeout = false
    let nextTimeout = root.savedIdleScreensaver > 0 ? root.savedIdleScreensaver : 150
    let nextCycle = 28
    let nextFps = 20
    let nextHidpi = false
    let nextAutoDownload = true
    let nextClaimIdle = true
    let nextClaimMenu = true

    try {
      const cfg = JSON.parse(String(rawText || "{}"))
      if (cfg && cfg.idle && typeof cfg.idle.screensaver === "number" && cfg.idle.screensaver > 0) {
        nextTimeout = clampInt(cfg.idle.screensaver, nextTimeout, 1, 86400)
      }
      const plugins = cfg && Array.isArray(cfg.plugins) ? cfg.plugins : []
      for (let i = 0; i < plugins.length; i++) {
        const entry = plugins[i]
        if (!entry || entry.id !== root.pluginId) continue
        if (entry.timeoutSeconds !== undefined) {
          explicitTimeout = true
          nextTimeout = clampInt(entry.timeoutSeconds, nextTimeout, 0, 86400)
        }
        if (entry.cycleSeconds !== undefined) nextCycle = clampInt(entry.cycleSeconds, nextCycle, 0, 86400)
        if (entry.fps !== undefined) nextFps = clampInt(entry.fps, nextFps, 1, 120)
        if (typeof entry.hidpi === "boolean") nextHidpi = entry.hidpi
        if (typeof entry.autoDownload === "boolean") nextAutoDownload = entry.autoDownload
        if (typeof entry.claimIdleScreensaver === "boolean") nextClaimIdle = entry.claimIdleScreensaver
        else if (typeof entry.claimScreensaverOff === "boolean") nextClaimIdle = entry.claimScreensaverOff
        if (typeof entry.claimMenuButton === "boolean") nextClaimMenu = entry.claimMenuButton
        break
      }
    } catch (e) {
      // Keep the last valid configuration on transient/invalid shell.json edits.
      return
    }

    root.hasExplicitTimeout = explicitTimeout
    root.timeoutSeconds = nextTimeout
    root.cycleSeconds = nextCycle
    root.fps = nextFps
    root.hidpi = nextHidpi
    root.autoDownload = nextAutoDownload
    root.claimIdleScreensaver = nextClaimIdle
    root.claimMenuButton = nextClaimMenu

    if (root.completed && prevClaimIdle !== nextClaimIdle) {
      if (nextClaimIdle) root.claimIdle()
      else root.releaseIdle()
    }
    if (root.completed && prevClaimMenu !== nextClaimMenu) {
      if (nextClaimMenu) root.claimMenu()
      else root.releaseMenu()
    }
  }

  function show(creatureName) {
    if (sessionLocked) return false
    const rawTarget = creatureName !== undefined ? String(creatureName).trim() : ""
    let canonical = ""
    if (rawTarget !== "") {
      canonical = findCreature(rawTarget)
      if (canonical === "") {
        console.log("math-menagerie-screensaver: unknown creature '" + rawTarget + "'")
        return false
      }
    }

    if (!binaryReady) {
      pendingCreature = canonical
      ensureBinary()
      return true
    }

    if (runner.running) {
      if (canonical !== "") {
        pendingCreature = canonical
        runner.signal(15) // SIGTERM; restarted with new creature on exit
      }
      return true
    }

    const cmd = [
      binaryPath,
      "--cycle", String(cycleSeconds),
      "--fps", String(fps),
      "--status-file", statusPath
    ]
    if (hidpi) cmd.push("--hidpi")
    if (canonical !== "") {
      cmd.push("--creature")
      cmd.push(canonical)
      currentCreature = canonical
    }
    runner.command = cmd
    runner.running = true
    launchGraceActive = true
    launchGraceTimer.restart()
    return true
  }

  function hide() {
    pendingCreature = ""
    launchGraceActive = false
    launchGraceTimer.stop()
    if (runner.running) runner.signal(15) // SIGTERM
  }

  function nextCreature() {
    if (runner.running) runner.signal(10) // SIGUSR1
  }

  function prevCreature() {
    if (runner.running) runner.signal(12) // SIGUSR2
  }

  function findCreature(name) {
    const wanted = String(name || "").toLowerCase().trim()
    for (let i = 0; i < creatureNames.length; i++) {
      if (creatureNames[i].toLowerCase() === wanted) return creatureNames[i]
    }
    return ""
  }

  function refreshStayAwake() {
    if (!stayAwakeProbe.running) stayAwakeProbe.running = true
  }

  function refreshScreensaverOff() {
    if (!screensaverOffProbe.running) screensaverOffProbe.running = true
  }

  function startBinaryFetch() {
    if (!root.autoDownload) {
      if (!root.binaryReady) {
        root.pendingCreature = ""
        console.log("math-menagerie-screensaver: binary is missing or unverified and autoDownload is disabled; run build.sh or enable autoDownload")
      }
      return
    }
    if (binaryFetch.running) return
    root.binaryFetchTimedOut = false
    binaryFetch.running = true
    binaryFetchTimeout.restart()
  }

  function ensureBinary() {
    if (binaryCheck.running || binaryFetch.running) return
    // Verify managed release binaries (pinned tag + SHA-256) or accept an
    // explicit user-built binary stamped "local" by build.sh before launching.
    binaryCheck.running = true
  }

  function claimIdle() {
    if (!root.claimIdleScreensaver) return
    if (!idleClaimProcess.running) idleClaimProcess.running = true
  }

  function releaseIdle() {
    if (!idleReleaseProcess.running) idleReleaseProcess.running = true
  }

  function claimMenu() {
    if (!root.claimMenuButton) return
    if (!menuClaimProcess.running) menuClaimProcess.running = true
  }

  function releaseMenu() {
    if (!menuReleaseProcess.running) menuReleaseProcess.running = true
  }

  function maybeRestoreStockScreensaver() {
    // Only restore idle.screensaver, legacy screensaver-off, and menu override
    // when the plugin is actually disabled/removed (not during shell restart or logout).
    Quickshell.execDetached([
      "bash", "-c",
      "sleep 0.5; python3 \"$1\" release-if-disabled --plugin-id \"$2\" --config \"$3\" --menu \"$4\" --state-dir \"$5\"",
      "_", root.integrateScript, root.pluginId, root.shellConfigPath, root.menuExtPath, root.stateDir
    ])
  }

  onSessionLockedChanged: {
    if (sessionLocked && active) hide()
  }

  Component.onCompleted: {
    root.completed = true
    refreshStayAwake()
    refreshScreensaverOff()
    ensureBinary()
    claimIdle()
    claimMenu()
  }

  Component.onDestruction: {
    pendingCreature = ""
    binaryFetchTimeout.stop()
    if (binaryFetch.running) binaryFetch.signal(15)
    if (runner.running) runner.signal(15)
    maybeRestoreStockScreensaver()
  }

  FileView {
    id: shellConfigFile
    path: root.shellConfigPath
    blockLoading: true
    watchChanges: true
    printErrors: false
    onLoaded: root.applyShellConfig(text())
    onFileChanged: reload()
  }

  Process {
    id: binaryCheck
    command: ["bash", root.fetchScript, "--verify"]
    onExited: function(exitCode) {
      if (exitCode === 0) {
        root.binaryReady = true
        if (root.pendingCreature !== "") {
          const next = root.pendingCreature
          root.pendingCreature = ""
          Qt.callLater(function() { root.show(next) })
        }
      } else {
        root.binaryReady = false
        root.startBinaryFetch()
      }
    }
  }

  Process {
    id: binaryFetch
    command: ["bash", root.fetchScript]
    onExited: function(exitCode) {
      binaryFetchTimeout.stop()
      const timedOut = root.binaryFetchTimedOut
      root.binaryFetchTimedOut = false
      if (exitCode === 0 && !timedOut) {
        root.binaryReady = true
        if (root.pendingCreature !== "") {
          const next = root.pendingCreature
          root.pendingCreature = ""
          Qt.callLater(function() { root.show(next) })
        }
      } else {
        if (!root.binaryReady) root.pendingCreature = ""
        console.log("math-menagerie-screensaver: binary fetch failed (" + (timedOut ? "timed out" : "exit " + exitCode) + ")")
      }
    }
  }

  Timer {
    id: binaryFetchTimeout
    interval: root.binaryFetchTimeoutMs
    repeat: false
    onTriggered: {
      if (!binaryFetch.running) return
      root.binaryFetchTimedOut = true
      binaryFetch.signal(15)
    }
  }

  FileView {
    id: idleMarkerFile
    path: root.idleMarkerPath
    blockLoading: true
    watchChanges: true
    printErrors: false
    onLoaded: {
      const n = Number(String(text() || "").trim())
      if (isFinite(n) && n > 0) {
        root.savedIdleScreensaver = Math.min(86400, Math.max(1, Math.round(n)))
        if (!root.hasExplicitTimeout) root.timeoutSeconds = root.savedIdleScreensaver
      }
    }
    onFileChanged: reload()
  }

  Process {
    id: idleClaimProcess
    command: ["python3", root.integrateScript, "claim-idle", "--config", root.shellConfigPath, "--state-dir", root.stateDir]
    onExited: {
      idleMarkerFile.reload()
      root.refreshScreensaverOff()
    }
  }

  Process {
    id: idleReleaseProcess
    command: ["python3", root.integrateScript, "release-idle", "--config", root.shellConfigPath, "--state-dir", root.stateDir]
  }

  Process {
    id: menuClaimProcess
    command: ["python3", root.integrateScript, "claim-menu", "--menu", root.menuExtPath, "--state-dir", root.stateDir]
  }

  Process {
    id: menuReleaseProcess
    command: ["python3", root.integrateScript, "release-menu", "--menu", root.menuExtPath, "--state-dir", root.stateDir]
  }

  Process {
    id: runner
    onExited: function() {
      root.launchGraceActive = false
      launchGraceTimer.stop()
      if (root.pendingCreature !== "") {
        const next = root.pendingCreature
        root.pendingCreature = ""
        Qt.callLater(function() { root.show(next) })
      }
    }
  }

  IdleMonitor {
    id: idleMonitor
    timeout: root.timeoutSeconds
    enabled: root.binaryReady && !root.stayAwake && !root.screensaverOff && !root.sessionLocked && root.timeoutSeconds > 0
    respectInhibitors: true
    onIsIdleChanged: {
      if (isIdle) root.show()
      else if (root.active && !root.launchGraceActive) root.hide()
    }
  }

  Timer {
    id: launchGraceTimer
    interval: 600
    repeat: false
    onTriggered: root.launchGraceActive = false
  }

  Process {
    id: stayAwakeProbe
    command: [
      "bash", "-c",
      "dir=\"$1\"; mkdir -p \"$dir\"; if [[ -f \"$dir/stay-awake\" ]]; then echo yes; else echo no; fi",
      "_", root.stayAwakeDir
    ]
    stdout: SplitParser {
      onRead: function(line) {
        root.stayAwake = String(line).trim() === "yes"
        if (root.stayAwake && root.active) root.hide()
      }
    }
    onExited: stayAwakeWatcher.reload()
  }

  FileView {
    id: stayAwakeWatcher
    path: root.stayAwakeDir
    watchChanges: true
    printErrors: false
    onFileChanged: root.refreshStayAwake()
  }

  Process {
    id: screensaverOffProbe
    command: [
      "bash", "-c",
      "dir=\"$1\"; mkdir -p \"$dir\"; if [[ -f \"$dir/screensaver-off\" ]]; then echo yes; else echo no; fi",
      "_", root.togglesDir
    ]
    stdout: SplitParser {
      onRead: function(line) {
        root.screensaverOff = String(line).trim() === "yes"
      }
    }
    onExited: togglesWatcher.reload()
  }

  FileView {
    id: togglesWatcher
    path: root.togglesDir
    watchChanges: true
    printErrors: false
    onFileChanged: root.refreshScreensaverOff()
  }

  FileView {
    id: statusWatcher
    path: root.statusPath
    watchChanges: true
    printErrors: false
    onLoaded: {
      const canonical = root.findCreature(String(text() || "").trim())
      if (canonical !== "") root.currentCreature = canonical
    }
    onFileChanged: reload()
  }

  ShellIpc {
    target: "creatures"

    function show(): void {
      root.show()
    }

    function hide(): void {
      root.hide()
    }

    function next(): string {
      if (!root.active) {
        root.show()
        return root.currentCreature
      }
      root.nextCreature()
      return "switched"
    }

    function prev(): string {
      if (!root.active) {
        root.show()
        return root.currentCreature
      }
      root.prevCreature()
      return "switched"
    }

    function list(): string {
      return JSON.stringify(root.creatureNames)
    }

    function set(name: string): string {
      const canonical = root.findCreature(name)
      if (canonical === "") return "unknown creature: " + name
      root.show(canonical)
      return canonical
    }

    function status(): string {
      return JSON.stringify({
        backend: "rust",
        binaryReady: root.binaryReady,
        active: root.active,
        stayAwake: root.stayAwake,
        screensaverOff: root.screensaverOff,
        sessionLocked: root.sessionLocked,
        timeoutSeconds: root.timeoutSeconds,
        cycleSeconds: root.cycleSeconds,
        fps: root.fps,
        hidpi: root.hidpi,
        autoDownload: root.autoDownload,
        claimIdleScreensaver: root.claimIdleScreensaver,
        claimMenuButton: root.claimMenuButton,
        creature: root.currentCreature,
        total: root.creatureNames.length
      })
    }
  }
}
