// IVE mock: group runs (a proposal, DESIGN.md "Group runs"). A `[group.<key>]` in a .run.toml names run
// configurations of the same file (`runs = ["app", "web"]`); running it starts every member side by side, each after
// its own `before` steps. The group is a row in Processes with its members under it; Restart and Stop on it act on
// every member, on a member row on that member alone. The Mock menu's "Group run" picks what a click opens:
//   switch: one group tab, a switcher with one entry per member, one output at a time
//   stack:  one group tab, every member's output stacked
//   tabs:   no group tab; the group row folds, a member row opens that run's own tab (as today)
(function () {
  'use strict';

  // the looks the Mock menu and #glook= pick from
  var LOOKS = Object.freeze(['switch', 'stack', 'tabs']);

  function groupKey(co, folder, key) { return 'grp:' + co + folder + '#' + key; }

  window.IVE_GROUPS = {
    looks: LOOKS,
    state: function () {
      return {
        groupLook: 'switch',
        // started groups, { co, folder, key }; one per configuration and checkout, until removed
        groupRuns: []
      };
    },
    methods: {
      groupConfig: function (g) { return this.config(g.folder, g.key); },
      // A member's run: the latest of its configuration in the group's checkout; null before it first started.
      memberRun: function (g, key) { return this.runsOf(g.co, g.folder).find(function (c) { return c.key === key; }) || null; },
      isMemberLive: function (run) { return run !== null && run.state !== 'exited'; },
      isMemberFailed: function (run) { return run !== null && this.runTone(run) === 'failed'; },

      // ● 2 running · … starting · 1 of 2 running · ● 1 of 2 running · ✕ web exited 1 · ■ stopped; a failed member's
      // ✕ follows the count. Only a member in the running state counts as running; one still in its before steps starts.
      groupLabel: function (g) {
        var self = this;
        var keys = this.groupConfig(g).runs;
        var runs = keys.map(function (k) { return self.memberRun(g, k); });
        var live = runs.filter(this.isMemberLive).length;
        var running = runs.filter(function (r) { return r !== null && r.state === 'running'; }).length;
        var failed = keys.filter(function (k, i) { return self.isMemberFailed(runs[i]); });
        var why = failed.map(function (k) { return ' · ✕ ' + k + ' ' + self.runStatus(self.memberRun(g, k)); }).join('');
        var tone = failed.length ? 'failed' : running < live ? 'muted' : 'running';
        if (live === 0) return failed.length ? { text: why.slice(3), tone: tone } : { text: '■ stopped', tone: 'muted' };
        if (running === runs.length) return { text: '● ' + running + ' running', tone: tone };
        var count = running + ' of ' + runs.length + ' running';
        return { text: (running < live ? '… starting · ' : '● ') + count + why, tone: tone };
      },
      isGroupLive: function (g) {
        var self = this;
        return this.groupConfig(g).runs.some(function (k) { return self.isMemberLive(self.memberRun(g, k)); });
      },
      groupActions: function (g, where) {
        var self = this;
        if (this.isGroupLive(g)) {
          return [{ icon: 'restart.svg', title: 'Restart all', run: function () { self.startGroup({ co: g.co, folder: g.folder, key: g.key, where: where }); } },
                  { icon: 'stop.svg', title: 'Stop all', run: function () { self.stopGroup(g); } }];
        }
        return [{ icon: 'run.svg', title: 'Start all', run: function () { self.startGroup({ co: g.co, folder: g.folder, key: g.key, where: where }); } },
                { icon: 'close.svg', title: 'Remove', run: function () { self.removeGroup(g); } }];
      },

      // Run and Restart all: each member restarts (or starts), its before steps first; the group's tab shows, or in
      // the tabs look its row unfolds.
      startGroup: function (request) {
        var self = this;
        var cfg = this.config(request.folder, request.key);
        var names = this.missingVars(request.folder, request.key);
        if (names.length) { this.openVarsTab(request, names); return; }
        var g = this.groupRun(request.co, request.folder, request.key);
        cfg.runs.forEach(function (k) {
          var run = self.memberRun(g, k);
          if (self.isMemberLive(run)) self.stopRun(run);
          self.startChain({ co: g.co, folder: g.folder, key: k, where: 'stay' });
        });
        this.showGroup(g, request.where);
      },
      // The started group of a configuration in a checkout, or null.
      startedGroup: function (co, folder, key) {
        return this.groupRuns.find(function (g) { return g.co === co && g.folder === folder && g.key === key; }) || null;
      },
      groupRun: function (co, folder, key) {
        var found = this.startedGroup(co, folder, key);
        if (found !== null) return found;
        this.groupRuns.push({ co: co, folder: folder, key: key });
        return this.groupRuns[this.groupRuns.length - 1];
      },
      stopGroup: function (g) {
        var self = this;
        this.groupConfig(g).runs.forEach(function (k) { var run = self.memberRun(g, k); if (run !== null) self.stopRun(run); });
      },
      // Remove: the group's row, its members' exited runs and the group's tab go.
      removeGroup: function (g) {
        var self = this;
        this.groupConfig(g).runs.forEach(function (k) { var run = self.memberRun(g, k); if (run !== null) self.closeRun(run); });
        var tab = this.tabs.find(function (t) { return t.key === groupKey(g.co, g.folder, g.key); });
        if (tab) this.closeTab(tab);
        this.groupRuns = this.groupRuns.filter(function (x) { return x !== g; });
      },
      showGroup: function (g, where) {
        if (where === 'stay') return;
        var folder = 'wf:' + g.co + '/processes';
        var row = groupKey(g.co, g.folder, g.key);
        this.toggled = this.toggled.filter(function (key) { return key !== folder && key !== 'fs:' + folder && key !== row; });
        if (this.groupLook !== 'tabs') this.openGroupTab(g, null);
      },
      openGroupTab: function (g, member) {
        var key = groupKey(g.co, g.folder, g.key);
        var open = this.tabs.find(function (t) { return t.key === key; });
        var sub = member || (open ? open.sub : this.groupConfig(g).runs[0]);
        this.openTab({ key: key, kind: 'group', title: this.groupConfig(g).name, co: g.co, project: g.co.split('@')[0], folder: g.folder, group: g.key, sub: sub });
        var tab = this.tabs.find(function (t) { return t.key === key; });
        tab.sub = sub;
      },
      groupOfTab: function (tab) {
        return this.startedGroup(tab.co, tab.folder, tab.group);
      },

      // Processes: terminals and Claude Code, then each started group with its members' runs under it, then the other
      // runs (before steps among them).
      processNodes: function (co, processes) {
        var self = this;
        var groups = this.groupRuns.filter(function (g) { return g.co === co.id; });
        var members = groups.flatMap(function (g) { return self.groupConfig(g).runs.map(function (k) { return self.memberRun(g, k); }); });
        var plain = processes.filter(function (c) { return members.includes(c) === false; });
        var shells = plain.filter(function (c) { return c.kind !== 'run'; });
        var runs = plain.filter(function (c) { return c.kind === 'run'; });
        return shells.map(this.processNode, this)
          .concat(groups.map(function (g) { return self.groupNode(g); }))
          .concat(runs.map(this.processNode, this));
      },
      groupNode: function (g) {
        var self = this;
        var cfg = this.groupConfig(g);
        var key = groupKey(g.co, g.folder, g.key);
        var children = cfg.runs.map(function (k) { return self.memberNode(g, k); }).filter(Boolean);
        var tabs = this.groupLook === 'tabs';
        return { key: key, label: cfg.name, icon: 'run.svg', open: true, children: children, state: this.groupLabel(g),
          hint: cfg.name + ' (group.' + cfg.key + '): ' + cfg.runs.join(' + ') + ' · ' + g.folder.slice(1) + '/.run.toml',
          tab: tabs ? undefined : key, actions: this.groupActions(g, 'tab'),
          click: tabs ? undefined : function () { self.openGroupTab(g, null); } };
      },
      // A member row: as any run's; in the switch and stack looks its click shows it in the group's tab.
      memberNode: function (g, k) {
        var self = this;
        var run = this.memberRun(g, k);
        if (run === null) return null;
        var node = this.processNode(run);
        node.key = 'gm:' + run.id;
        if (this.groupLook === 'tabs') return node;
        var key = groupKey(g.co, g.folder, g.key);
        var shown = this.tabs.find(function (t) { return t.key === key; });
        // only the shown member's row is selected with the group's; the others select nothing (not their own run tab)
        node.tab = shown && shown.sub === k ? key : undefined;
        node.click = function () { self.openGroupTab(g, k); };
        return node;
      },

      // The run configurations tab's row of a group: its members' state, Start all / Restart all / Stop all.
      groupConfigNode: function (co, folder, cfg, where) {
        var self = this;
        var g = this.startedGroup(co.id, folder, cfg.key);
        var start = function () { self.startGroup({ co: co.id, folder: folder, key: cfg.key, where: where || 'tab' }); };
        return { key: 'rc:' + co.id + folder + '#' + cfg.key, tab: g ? groupKey(co.id, folder, cfg.key) : undefined, label: cfg.name,
          icon: 'run-config.svg', slot: true, state: g ? this.groupLabel(g) : null,
          hint: cfg.name + ' (group.' + cfg.key + '): ' + this.shownCommand(co, folder, cfg),
          click: g && this.groupLook !== 'tabs' ? function () { self.openGroupTab(g, null); } : undefined,
          pinned: g === null, actions: g ? this.groupActions(g, where || 'tab') : [{ icon: 'run.svg', title: 'Run all', run: start }] };
      },

      // ---- the group's tab (group-tab.html) ----
      groupTabRuns: function (tab) {
        var g = this.groupOfTab(tab);
        if (g === null) return [];
        var self = this;
        var co = this.checkout(g.co);
        return this.groupConfig(g).runs.map(function (k) {
          var cfg = self.config(g.folder, k);
          return { key: k, cfg: cfg, command: self.shownCommand(co, g.folder, cfg), run: self.memberRun(g, k) };
        });
      },
      groupMemberState: function (m) { return m.run ? this.runLabel(m.run) : { text: 'not started', tone: 'muted' }; },
      groupMemberLines: function (m) { return m.run ? m.run.lines : []; },

      // ---- the hub (hub.js hubConfigs) ----
      // A group's live state in a checkout: its label while a member is live, else null.
      groupStateIn: function (co, folder, key) {
        var g = this.startedGroup(co, folder, key);
        return g !== null && this.isGroupLive(g) ? this.groupLabel(g).text : null;
      },
      // Enter on a group: shows it while a member is live, else starts it (asking for missing values first).
      openGroupIn: function (co, folder, key) {
        var g = this.startedGroup(co, folder, key);
        if (g !== null && this.isGroupLive(g)) { this.showGroup(g, 'tab'); return; }
        this.requestRun(co, folder, key, 'tab');
      }
    }
  };
})();
