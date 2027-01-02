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
  readonly property string stayAwakeDir: stateDir + "/indicators"
  readonly property string pluginDir: decodeURIComponent(String(Qt.resolvedUrl(".")).replace(/^file:\/\//, "").replace(/\/$/, ""))
  readonly property string binaryPath: pluginDir + "/bin/creatures-screensaver"
  readonly property string fetchScript: pluginDir + "/fetch-binary.sh"
  readonly property string statusDir: xdgRuntimeDir.startsWith("/") ? xdgRuntimeDir : stateDir
  readonly property string statusPath: statusDir + "/creatures-screensaver.status"
  readonly property int binaryFetchTimeoutMs: 75000

  // Optional user overrides read from this plugin's entry in shell.json.
  property int timeoutSeconds: 150
  property int cycleSeconds: 28
  property int fps: 20
  property bool hidpi: false
  property bool autoDownload: true
  property bool claimScreensaverOff: true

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
    const prevClaimOff = root.claimScreensaverOff
    let nextTimeout = 150
    let nextCycle = 28
    let nextFps = 20
    let nextHidpi = false
    let nextAutoDownload = true
    let nextClaimOff = true

    try {
      const cfg = JSON.parse(String(rawText || "{}"))
      const plugins = cfg && Array.isArray(cfg.plugins) ? cfg.plugins : []
      for (let i = 0; i < plugins.length; i++) {
        const entry = plugins[i]
        if (!entry || entry.id !== root.pluginId) continue
        if (entry.timeoutSeconds !== undefined) nextTimeout = clampInt(entry.timeoutSeconds, nextTimeout, 0, 86400)
        if (entry.cycleSeconds !== undefined) nextCycle = clampInt(entry.cycleSeconds, nextCycle, 0, 86400)
        if (entry.fps !== undefined) nextFps = clampInt(entry.fps, nextFps, 1, 120)
        if (typeof entry.hidpi === "boolean") nextHidpi = entry.hidpi
        if (typeof entry.autoDownload === "boolean") nextAutoDownload = entry.autoDownload
        if (typeof entry.claimScreensaverOff === "boolean") nextClaimOff = entry.claimScreensaverOff
        break
      }
    } catch (e) {
      // Keep the last valid configuration on transient/invalid shell.json edits.
      return
    }

    root.timeoutSeconds = nextTimeout
    root.cycleSeconds = nextCycle
    root.fps = nextFps
    root.hidpi = nextHidpi
    root.autoDownload = nextAutoDownload
    root.claimScreensaverOff = nextClaimOff

    if (root.completed && prevClaimOff !== nextClaimOff) {
      if (nextClaimOff) root.claimStockScreensaverOff()
      else root.releaseOwnedScreensaverOff()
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

  function claimStockScreensaverOff() {
    if (!root.claimScreensaverOff) return
    if (!screensaverOffClaim.running) screensaverOffClaim.running = true
  }

  function releaseOwnedScreensaverOff() {
    if (!screensaverOffRelease.running) screensaverOffRelease.running = true
  }

  function maybeRestoreStockScreensaver() {
    // Only restore screensaver-off when the plugin is actually disabled/removed
    // (still enabled in shell.json during shell restart or logout), and only if
    // this plugin itself turned screensaver-off on.
    Quickshell.execDetached([
      "bash", "-c",
      "sleep 0.5; " +
      "id=\"$1\"; state_dir=\"$2\"; cfg=\"$3\"; " +
      "marker=\"$state_dir/math-menagerie-owned-screensaver-off\"; " +
      "toggle=\"$state_dir/toggles/screensaver-off\"; " +
      "if [[ -f \"$marker\" && -f \"$cfg\" ]] && command -v jq >/dev/null 2>&1; then " +
      "  status=0; " +
      "  jq -e --arg id \"$id\" '((.disabledPlugins // []) | index($id)) == null and ((.plugins // []) | any(.id == $id and (.enabled != false)))' \"$cfg\" >/dev/null 2>&1 || status=$?; " +
      "  if [[ \"$status\" -eq 1 ]]; then rm -f \"$toggle\" \"$marker\"; fi; " +
      "fi",
      "_", root.pluginId, root.stateDir, root.shellConfigPath
    ])
  }

  onSessionLockedChanged: {
    if (sessionLocked && active) hide()
  }

  Component.onCompleted: {
    root.completed = true
    refreshStayAwake()
    ensureBinary()
    claimStockScreensaverOff()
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

  Process {
    id: screensaverOffClaim
    command: [
      "bash", "-c",
      "state_dir=\"$1\"; " +
      "mkdir -p \"$state_dir/toggles\"; " +
      "toggle=\"$state_dir/toggles/screensaver-off\"; " +
      "marker=\"$state_dir/math-menagerie-owned-screensaver-off\"; " +
      "if [[ ! -f \"$toggle\" ]]; then touch \"$toggle\" \"$marker\"; fi",
      "_", root.stateDir
    ]
  }

  Process {
    id: screensaverOffRelease
    command: [
      "bash", "-c",
      "state_dir=\"$1\"; " +
      "toggle=\"$state_dir/toggles/screensaver-off\"; " +
      "marker=\"$state_dir/math-menagerie-owned-screensaver-off\"; " +
      "if [[ -f \"$marker\" ]]; then rm -f \"$toggle\" \"$marker\"; fi",
      "_", root.stateDir
    ]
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
    enabled: root.binaryReady && !root.stayAwake && !root.sessionLocked && root.timeoutSeconds > 0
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
        sessionLocked: root.sessionLocked,
        timeoutSeconds: root.timeoutSeconds,
        cycleSeconds: root.cycleSeconds,
        fps: root.fps,
        hidpi: root.hidpi,
        autoDownload: root.autoDownload,
        claimScreensaverOff: root.claimScreensaverOff,
        creature: root.currentCreature,
        total: root.creatureNames.length
      })
    }
  }
}
