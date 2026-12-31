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
  readonly property string stateDir: home + "/.local/state/omarchy"
  readonly property string stayAwakeDir: stateDir + "/indicators"
  readonly property string pluginDir: String(Qt.resolvedUrl(".")).replace(/^file:\/\//, "").replace(/\/$/, "")
  readonly property string binaryPath: pluginDir + "/bin/creatures-screensaver"
  readonly property string fetchScript: pluginDir + "/fetch-binary.sh"
  readonly property string statusPath: "/tmp/creatures-screensaver-" + Quickshell.env("USER") + ".status"
  readonly property int timeoutSeconds: 150
  readonly property int cycleSeconds: 28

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
  property string currentCreature: "Sea Feather"
  property string pendingCreature: ""
  property bool launchGraceActive: false

  readonly property bool sessionLocked: !!(shell && shell.sessionLocked)
  readonly property bool active: runner.running

  function show(creatureName) {
    if (sessionLocked) return
    if (!binaryReady) {
      pendingCreature = creatureName !== undefined ? String(creatureName).trim() : ""
      ensureBinary()
      return
    }
    var target = creatureName !== undefined && String(creatureName).trim() !== ""
      ? String(creatureName).trim()
      : ""

    if (runner.running) {
      if (target !== "") {
        pendingCreature = target
        runner.signal(15) // SIGTERM; restarted with new creature on exit
      }
      return
    }

    var cmd = [binaryPath, "--cycle", String(cycleSeconds), "--status-file", statusPath]
    if (target !== "") {
      cmd.push("--creature")
      cmd.push(target)
      currentCreature = target
    }
    runner.command = cmd
    runner.running = true
    launchGraceActive = true
    launchGraceTimer.restart()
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
    var wanted = String(name || "").toLowerCase().trim()
    for (var i = 0; i < creatureNames.length; i++) {
      if (creatureNames[i].toLowerCase() === wanted) return creatureNames[i]
    }
    return ""
  }

  function refreshStayAwake() {
    if (!stayAwakeProbe.running) stayAwakeProbe.running = true
  }

  function ensureBinary() {
    if (!binaryCheck.running && !binaryFetch.running) binaryCheck.running = true
  }

  function claimStockScreensaverOff() {
    if (!screensaverOffClaim.running) screensaverOffClaim.running = true
  }

  function maybeRestoreStockScreensaver() {
    // Only restore screensaver-off when the plugin is actually disabled/removed
    // (still listed in shell.json during shell restart or logout), and only if
    // this plugin itself turned screensaver-off on.
    Quickshell.execDetached([
      "bash", "-c",
      "sleep 0.5; " +
      "marker=\"$HOME/.local/state/omarchy/math-menagerie-owned-screensaver-off\"; " +
      "toggle=\"$HOME/.local/state/omarchy/toggles/screensaver-off\"; " +
      "cfg=\"$HOME/.config/omarchy/shell.json\"; " +
      "if [[ -f \"$marker\" ]]; then " +
      "  if ! jq -e --arg id '" + root.pluginId + "' '(.plugins // []) | any(.id == $id and (.enabled // true))' \"$cfg\" >/dev/null 2>&1; then " +
      "    rm -f \"$toggle\" \"$marker\"; " +
      "  fi; " +
      "fi"
    ])
  }

  onSessionLockedChanged: {
    if (sessionLocked && active) hide()
  }

  Component.onCompleted: {
    refreshStayAwake()
    ensureBinary()
    claimStockScreensaverOff()
  }

  Component.onDestruction: {
    pendingCreature = ""
    if (runner.running) runner.signal(15)
    maybeRestoreStockScreensaver()
  }

  Process {
    id: binaryCheck
    command: ["test", "-x", root.binaryPath]
    onExited: function(exitCode) {
      if (exitCode === 0) {
        root.binaryReady = true
        if (root.pendingCreature !== "") {
          var next = root.pendingCreature
          root.pendingCreature = ""
          Qt.callLater(function() { root.show(next) })
        }
      } else {
        root.binaryReady = false
        binaryFetch.running = true
      }
    }
  }

  Process {
    id: binaryFetch
    command: ["bash", root.fetchScript]
    onExited: function(exitCode) {
      if (exitCode === 0) {
        root.binaryReady = true
        if (root.pendingCreature !== "") {
          var next = root.pendingCreature
          root.pendingCreature = ""
          Qt.callLater(function() { root.show(next) })
        }
      } else {
        console.log("math-menagerie-screensaver: binary fetch failed (exit " + exitCode + "); run " + root.pluginDir + "/build.sh")
      }
    }
  }

  Process {
    id: screensaverOffClaim
    command: [
      "bash", "-c",
      "mkdir -p \"$HOME/.local/state/omarchy/toggles\"; " +
      "toggle=\"$HOME/.local/state/omarchy/toggles/screensaver-off\"; " +
      "marker=\"$HOME/.local/state/omarchy/math-menagerie-owned-screensaver-off\"; " +
      "if [[ ! -f \"$toggle\" ]]; then touch \"$toggle\" \"$marker\"; fi"
    ]
  }

  Process {
    id: runner
    onExited: function() {
      launchGraceActive = false
      launchGraceTimer.stop()
      if (root.pendingCreature !== "") {
        var next = root.pendingCreature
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
    command: ["bash", "-c", "if [[ -f \"$HOME/.local/state/omarchy/indicators/stay-awake\" ]]; then echo yes; else echo no; fi"]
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
      var line = String(text() || "").trim()
      if (line !== "") root.currentCreature = line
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
      var canonical = root.findCreature(name)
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
        creature: root.currentCreature,
        total: root.creatureNames.length
      })
    }
  }
}
