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

  readonly property string home: Quickshell.env("HOME")
  readonly property string stayAwakeDir: home + "/.local/state/omarchy/indicators"
  readonly property string binaryPath: String(Qt.resolvedUrl("bin/creatures-screensaver")).replace(/^file:\/\//, "")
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
  property string currentCreature: "Sea Feather"
  property string pendingCreature: ""
  property bool launchGraceActive: false

  readonly property bool sessionLocked: !!(shell && shell.sessionLocked)
  readonly property bool active: runner.running

  function show(creatureName) {
    if (sessionLocked) return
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

  onSessionLockedChanged: {
    if (sessionLocked && active) hide()
  }

  Component.onCompleted: refreshStayAwake()
  Component.onDestruction: {
    pendingCreature = ""
    if (runner.running) runner.signal(15)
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
    enabled: !root.stayAwake && !root.sessionLocked && root.timeoutSeconds > 0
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
