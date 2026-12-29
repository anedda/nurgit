"""The simulated Tauri bridge: JavaScript that the test puts in every page, answering the commands of the app."""

BRIDGE = """
const F = %s;
window.__F = F;
window.__calls = [];
const hex = (i) => i.toString(16).padStart(40, '0');
const bigRow = (i) => ({ oid: hex(i), parents: [hex(i + 1)], author: 'Big Author', email: 'big@example.invalid', time: 1700000000 - i * 60,
  subject: 'Commit number ' + i, refs: [], graph: { node: 0, color: 0, width: 1, segments: [{ top: 0, bottom: null, color: 0 }, { top: null, bottom: 0, color: 0 }] } });
window.__cbid = 0; window.__cbs = {}; window.__listeners = {};
// What the app side would do: deliver an event to whoever listens to it.
window.__emit = (event, payload) => (window.__listeners[event] || []).forEach((id) => window.__cbs[id]({ event, id, payload }));
window.__TAURI_INTERNALS__ = {
  metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
  transformCallback: (cb) => { const id = ++window.__cbid; window.__cbs[id] = cb; return id; },
  convertFileSrc: (x) => x,
  invoke: async (cmd, args) => {
    window.__calls.push([cmd, args]);
    switch (cmd) {
      // The files of ~/.nurgit/ (settings, recents, state): here the storage of the page stands for the folder.
      case 'config_load': return window.localStorage.getItem('test.config.' + args.file);
      case 'config_save':
        if (window.__failConfig) throw { code: 'err.config.io', params: { file: args.file + '.json', detail: 'disk full' } };
        window.localStorage.setItem('test.config.' + args.file, args.contents); return null;
      case 'config_backup': return null;
      case 'config_path': return '/home/ada/.nurgit';
      case 'git_version': return F.version;
      // Rust keeps git and the editor (a file of the app); here the storage of the page stands for that file.
      case 'programs_get': return JSON.parse(window.localStorage.getItem('test.programs') || '{"git":null,"editor":null}');
      case 'programs_set': {
        if (window.__refusePrograms) throw { code: 'err.programs.refused', params: {} };
        const p = { git: args.git, editor: args.editor };
        window.localStorage.setItem('test.programs', JSON.stringify(p)); return p;
      }
      case 'git_identity': return window.__identity ||= { name: 'Ada', email: 'ada@example.com' };
      case 'set_git_identity':
        if (args.identity.email && !args.identity.email.includes('@')) throw { code: 'err.identity.email', params: {} };
        window.__identity = args.identity; return null;
      case 'analysis_overview': {
        const heat = new Array(168).fill(0);
        heat[3 * 24 + 10] = 8; heat[3 * 24 + 11] = 4; heat[0 * 24 + 23] = 1;
        return {
          query: args.query, commits: 120, commitsBefore: 100, contributors: 3, activeLastMonth: 2,
          repoBytes: 1572864, looseObjects: 40, prunableObjects: 12, garbageBytes: 0,
          branches: 4, staleBranches: 1, mergedBranches: 2,
          byMonth: [{ month: '2026-08', commits: 10 }, { month: '2026-09', commits: 90 }, { month: '2026-10', commits: 20 }],
          heat, allAuthors: ['Ada', 'Grace', 'Linus'], busFactor: 1, truncated: false,
          authors: [
            { name: 'Ada', email: 'ada@example.com', commits: 90, added: 5000, removed: 1200, files: 300 },
            { name: 'Grace', email: 'grace@example.com', commits: 20, added: 800, removed: 100, files: 50 },
            { name: 'Linus', email: 'linus@example.com', commits: 10, added: 100, removed: 10, files: 5 },
          ],
          languages: [{ name: 'TypeScript', lines: 600, files: 6 }, { name: 'Rust', lines: 300, files: 3 }, { name: 'Other', lines: 100, files: 2 }],
          totalLines: 1000,
        };
      }
      case 'analysis_hygiene': {
        return {
          files: 1200, trackedIgnored: ['logs/debug.log', 'build/out it.o'], trackedIgnoredTotal: 2,
          caseGroups: [{ paths: ['Readme.txt', 'readme.txt'] }],
          badNames: [{ path: 'docs/aux.txt', problems: ['reserved'] }, { path: 'what?.txt', problems: ['badCharacter', 'trailingDotOrSpace'] }],
          badNamesTotal: 2, eol: { lf: 1100, crlf: 90, mixed: 1 }, mixedEol: ['src/legacy.txt'],
          oddExec: ['notes.md'], oddExecTotal: 1,
          remoteBranches: [
            { name: 'origin/feature/dark-mode', remote: 'origin', time: 1700000000, author: 'Elena', ahead: 27, behind: 412, state: 'stale' },
            { name: 'origin/release/3.4', remote: 'origin', time: 1780000000, author: 'Giulia', ahead: 0, behind: 46, state: 'merged' },
            { name: 'origin/feature/checkout', remote: 'origin', time: 1790500000, author: 'Sara', ahead: 12, behind: 3, state: 'active' },
          ],
          remoteBranchCount: 3, remoteFlagged: 2,
          goneBranches: [
            { name: 'fix/done', upstream: 'origin/fix/done', merged: true, ahead: 0 },
            { name: 'wip/alone', upstream: 'origin/wip/alone', merged: false, ahead: 4 },
          ],
        };
      }
      case 'analysis_health': {
        return {
          query: args.query, commits: 400, truncated: false,
          hotspots: [
            { path: 'src/api/orders/OrderService.ts', commits: 312, complexity: 5000, score: 100, level: 'high' },
            { path: 'src/ui/CheckoutForm.tsx', commits: 268, complexity: 3000, score: 51, level: 'high' },
            { path: 'src/store/cartSlice.ts', commits: 203, complexity: 1200, score: 16, level: 'low' },
          ],
          coupling: [
            { a: 'src/api/orders/OrderService.ts', b: 'backend/billing/invoice.py', shared: 61, percent: 92, kind: 'otherFolder' },
            { a: 'src/utils/date.ts', b: 'src/utils/date.test.ts', shared: 52, percent: 78, kind: 'test' },
            { a: 'lib/a.rs', b: 'lib/b.rs', shared: 8, percent: 40, kind: 'sameFolder' },
          ],
          folders: [
            { name: 'backend/billing/', commits: 80, author: 'Marco', share: 91, level: 'high' },
            { name: 'src/ui/', commits: 120, author: 'Sara', share: 66, level: 'medium' },
            { name: 'docs/', commits: 30, author: 'Elena', share: 37, level: 'low' },
          ],
          suspects: [
            { oid: '7e2c4b0' + '0'.repeat(33), subject: 'wip', author: 'Luca', time: 1790000000, files: 14, reason: 'generic' },
            { oid: 'c91d3a8' + '0'.repeat(33), subject: '', author: 'Andrea', time: 1789000000, files: 3, reason: 'empty' },
            { oid: 'b30a9e2' + '0'.repeat(33), subject: 'Update dependencies', author: 'Sara', time: 1780000000, files: 3418, reason: 'manyFiles' },
          ],
        };
      }
      case 'analysis_process': {
        return {
          query: args.query, commits: 100, conforming: 83, truncated: false,
          byType: [
            { name: 'feat', count: 31 }, { name: 'fix', count: 27 }, { name: 'docs', count: 4 }, { name: 'style', count: 0 },
            { name: 'refactor', count: 9 }, { name: 'perf', count: 0 }, { name: 'test', count: 0 }, { name: 'build', count: 0 },
            { name: 'ci', count: 0 }, { name: 'chore', count: 12 }, { name: 'revert', count: 0 },
          ],
          badExamples: [{ name: 'update', count: 5 }, { name: 'wip', count: 3 }],
          sizeBuckets: [28, 40, 22, 8, 2], medianLines: 38, p90Lines: 192, medianGapSecs: 12000,
          fixMonths: [
            { month: '2026-08', commits: 40, quickFixes: 2 },
            { month: '2026-09', commits: 50, quickFixes: 11 },
            { month: '2026-10', commits: 10, quickFixes: 0 },
          ],
          tags: [
            { name: 'v3.4.0', time: 1790000000, daysSincePrevious: 38, commits: 698 },
            { name: 'v3.3.2', time: 1786000000, daysSincePrevious: 46, commits: 312 },
            { name: 'v3.2.0', time: 1780000000, daysSincePrevious: null, commits: null },
          ],
          medianTagDays: 42,
          branches: [
            { name: 'feature/dark-mode', time: 1700000000, author: 'Elena', ahead: 27, behind: 412, state: 'stale' },
            { name: 'release/3.4', time: 1780000000, author: 'Giulia', ahead: 0, behind: 46, state: 'merged' },
            { name: 'fix/cart', time: 1789000000, author: 'Luca', ahead: 2, behind: 31, state: 'behind' },
            { name: 'feature/checkout', time: 1790500000, author: 'Sara', ahead: 12, behind: 3, state: 'active' },
          ],
          branchCount: 4, flaggedBranches: 3,
        };
      }
      case 'analysis_size': {
        const MB = 1048576;
        return {
          query: args.query, repoBytes: 1900000000, objects: 214380, unreachableObjects: 5, unreachableBytes: 132000000,
          totalDisk: 1500 * MB, totalLogical: 2000 * MB,
          folders: [
            { name: 'assets', disk: 612 * MB, logical: 800 * MB, files: 14, topExtensions: ['.mp4', '.mov'] },
            { name: 'data', disk: 241 * MB, logical: 400 * MB, files: 9, topExtensions: ['.sql'] },
            { name: 'src', disk: 41 * MB, logical: 100 * MB, files: 300, topExtensions: ['.ts'] },
            { name: 'docs', disk: 2 * MB, logical: 3 * MB, files: 5, topExtensions: ['.md'] },
            { name: '.', disk: 1 * MB, logical: 1 * MB, files: 3, topExtensions: [] },
          ],
          growth: [
            { quarter: '2024-Q1', added: 469 * MB, cumulative: 469 * MB },
            { quarter: '2024-Q2', added: 0, cumulative: 469 * MB },
            { quarter: '2024-Q3', added: 173 * MB, cumulative: 642 * MB },
          ],
          files: [
            { path: 'assets/video/promo intro.mp4', size: 412 * MB, disk: 409 * MB, cumulativeDisk: 409 * MB, versions: 1, inHead: true, commit: 'a3f9c21' + '0'.repeat(33), author: 'Ada', time: 1700000000, subject: 'Add the promo video' },
            { path: "data/dumps/it's.sql", size: 241 * MB, disk: 38 * MB, cumulativeDisk: 114 * MB, versions: 3, inHead: false, commit: '9bd04e7' + '0'.repeat(33), author: 'Grace', time: 1690000000, subject: 'Dump' },
          ],
          over10: 37, over50: 9, over100: 3, historyOnlyBytes: 114 * MB,
        };
      }
      case 'repo_identity': {
        const local = window.__repoId ||= { name: null, email: null };
        const g = window.__identity ||= { name: 'Ada', email: 'ada@example.com' };
        return { local, effective: { name: local.name ?? g.name, email: local.email ?? g.email } };
      }
      case 'set_repo_identity':
        if (args.identity.email && !args.identity.email.includes('@')) throw { code: 'err.identity.email', params: {} };
        window.__repoId = args.identity; return null;
      case 'plugin:dialog|open': return F.repo.root;
      case 'open_repository': return F.repo;
      // A new object at every call, as the real command gives: the views that depend on the status see that it was read again.
      case 'git_status': return JSON.parse(JSON.stringify(window.__status || F.status));
      case 'file_diff': {
        const d = F.diffs[args.area + ':' + args.path];
        if (!d) throw { code: 'err.git.noChange', params: { path: args.path } };
        return d;
      }
      case 'commit': return { oid: 'abc1234', summary: args.message.split('\\n')[0] };
      case 'recent_commit_messages': return window.__recent || ['Newest subject\\n\\nNewest body', 'Same subject\\n\\nFirst', 'Same subject\\n\\nSecond', 'Fourth', 'L' + 'o'.repeat(200) + 'ng'];
      case 'last_commit_message': return 'Previous subject\\n\\nPrevious body';
      case 'history_load': {
        if (window.__big) {
          const rows = [];
          window.__hist = { total: 100000, maxWidth: 1, big: true };
          return { total: 100000, maxWidth: 1 };
        }
        window.__hist = F.history[args.scope];
        return { total: window.__hist.total, maxWidth: window.__hist.maxWidth };
      }
      case 'history_rows': {
        if (window.__hist.big) {
          const out = [];
          for (let i = args.start; i < Math.min(100000, args.start + args.count); i++) out.push(bigRow(i));
          return out;
        }
        return window.__hist.rows.slice(args.start, args.start + args.count);
      }
      case 'history_search': {
        const rows = window.__hist.rows, n = rows.length, q = args.filter.query.toLowerCase(), fd = args.filter.field;
        const start = args.from === null ? (args.forward ? 0 : n - 1) : (args.forward ? args.from + 1 : args.from + n - 1);
        for (let k = 0; k < n; k++) {
          const i = args.forward ? (start + k) %% n : (start + n - k) %% n;
          const r = rows[i];
          if (args.filter.since !== null && r.time < args.filter.since) continue;
          if (args.filter.until !== null && r.time > args.filter.until) continue;
          const bySubject = r.subject.toLowerCase().includes(q), byAuthor = r.author.toLowerCase().includes(q);
          if (fd === 'content') { if (r.subject.toLowerCase().includes('content:' + q)) return i; continue; }
          if (q === '' || (fd === 'author' ? byAuthor : fd === 'message' ? bySubject : bySubject || byAuthor)) return i;
        }
        return null;
      }
      case 'history_position': return window.__hist.big ? Number(BigInt('0x' + args.oid)) : (window.__hist.rows.findIndex((r) => r.oid === args.oid) >= 0 ? window.__hist.rows.findIndex((r) => r.oid === args.oid) : null);
      case 'commit_detail': {
        let detail = F.details[args.oid];
        if (!detail) {
          const i = Number(BigInt('0x' + args.oid));
          const p = { name: 'Big Author', email: 'big@example.invalid', time: 1700000000 - i * 60 };
          detail = { oid: args.oid, parents: [], author: p, committer: p, message: 'Commit number ' + i, files: [] };
        }
        // A test can give a commit another message (with a body, say).
        const message = (window.__messages || {})[args.oid];
        return message ? { ...detail, message } : detail;
      }
      case 'commit_containing':
        // A test can say where a commit is contained; otherwise it is on `main` (checked out), its copy on the server and a tag.
        return (window.__containing || {})[args.oid] || { branches: ['feature/i18n', 'main'], current: 'main', remotes: ['origin/main'], tags: ['v0.1.0'], more: 0 };
      case 'compare_commits': {
        const [x, y] = args.a < args.b ? [args.a, args.b] : [args.b, args.a];
        return { from: x, to: y, files: window.__cmpFiles || [{ path: 'src/a.txt', origPath: null, status: 'M' }, { path: 'new.txt', origPath: null, status: 'A' }] };
      }
      case 'compare_file_diff': return F.commitDiffs[Object.keys(F.commitDiffs)[0]];
      case 'commit_file_diff': return F.commitDiffs[args.oid + ':' + args.path] || { kind: 'binary' };
      case 'repo_files': return (window.__files ||= JSON.parse(JSON.stringify(F.files)));
      case 'commit_files': {
        // The tree of a commit: the files of the fixture, without date; a test can give another tree to a commit.
        window.__treeCalls = (window.__treeCalls || 0) + 1;
        return ((window.__trees || {})[args.oid]) || F.files.filter((f) => f.path !== 'notes.txt').map((f) => ({ path: f.path, size: f.size, modified: null }));
      }
      case 'commit_file': {
        window.__commitFileCalls = (window.__commitFileCalls || 0) + 1;
        const own = (window.__commitFiles || {})[args.oid + ':' + args.path];
        return own || F.fileContents[args.path] || { kind: 'missing' };
      }
      case 'repo_file': {
        window.__fileCalls = (window.__fileCalls || 0) + 1;
        return F.fileContents[args.path] || { kind: 'missing' };
      }
      case 'blame': {
        window.__blameCalls = (window.__blameCalls || 0) + 1;
        if (window.__blameError) throw { code: window.__blameError, params: { detail: args.path } };
        if (window.__blameHold) await new Promise((r) => { window.__blameRelease = r; });
        const b = F.blames[args.oid + ':' + args.path];
        if (!b) throw { code: 'err.blame.noFile', params: { detail: args.path } };
        return b;
      }
      case 'file_history': {
        const who = { name: 'Ada', email: 'ada@example.invalid', time: 1700000000 };
        return { truncated: false, commits: [
          { oid: 'c'.repeat(40), author: who, subject: 'Tidy ' + args.path, status: 'M', path: args.path, origPath: null },
          { oid: 'b'.repeat(40), author: who, subject: 'Rename it', status: 'R', path: args.path, origPath: 'old-' + args.path },
          { oid: 'a'.repeat(40), author: who, subject: 'First version', status: 'A', path: 'old-' + args.path, origPath: null },
        ] };
      }
      case 'restore_file': return null;
      case 'reflog': return { truncated: false, entries: [
        { index: 0, oid: 'c'.repeat(40), action: 'reset: moving to HEAD~2', subject: 'Back here', time: 1700000300 },
        { index: 1, oid: 'b'.repeat(40), action: 'commit: Work that seems lost', subject: 'Work that seems lost', time: 1700000200 },
        { index: 2, oid: 'a'.repeat(40), action: 'commit (initial): First', subject: 'First', time: 1700000100 },
      ] };
      case 'open_path':
        // The files named here are programs for the system: Rust refuses them unless the user said yes.
        if ((window.__programFiles || []).includes(args.path) && !args.allowProgram) throw { code: 'err.open.program', params: { name: args.path } };
        return null;
      case 'open_terminal': case 'open_editor': return null;
      case 'ignore_add': return { pattern: args.scope === 'extension' ? '*.' + args.path.split('.').pop() : args.scope === 'folder' ? '/' + args.path.split('/').slice(0, -1).join('/') + '/' : '/' + args.path, added: args.path !== 'notes.txt' || args.scope !== 'file' };
      case 'refs_list': return (window.__refs ||= JSON.parse(JSON.stringify(F.refs)));
      case 'branch_create': {
        const r = (window.__refs ||= JSON.parse(JSON.stringify(F.refs)));
        if (args.switch) { r.branches.forEach((b) => (b.current = false)); r.head = args.name; }
        r.branches.push({ name: args.name, oid: args.start || r.branches[0].oid, current: !!args.switch, upstream: null, ahead: 0, behind: 0, gone: false });
        r.branches.sort((a, b) => (a.name < b.name ? -1 : 1));
        return null;
      }
      case 'branch_switch': {
        const r = window.__refs; r.branches.forEach((b) => (b.current = b.name === args.name)); r.head = args.name; return null;
      }
      case 'branch_delete': {
        if (args.name === 'experiment' && !args.force) throw { code: 'err.branch.notMerged', params: { detail: args.name } };
        window.__refs.branches = window.__refs.branches.filter((b) => b.name !== args.name); return null;
      }
      case 'tag_create': window.__refs.tags.push({ name: args.name, oid: args.target || window.__refs.branches[0].oid, annotated: !!args.message }); return null;
      case 'tag_delete': window.__refs.tags = window.__refs.tags.filter((t) => t.name !== args.name); return null;
      case 'stash_push': window.__refs.stashes.unshift({ index: 0, oid: 'f'.repeat(40), message: 'On main: ' + (args.message || 'WIP') }); return null;
      case 'stash_drop': window.__refs.stashes.splice(args.index, 1); return null;
      case 'remotes_list': return (window.__remotes ||= [{ name: 'origin', url: '/srv/git/nurdiff.git', pushUrl: null }]);
      case 'remote_add': (window.__remotes ||= []).push({ name: args.name, url: args.url, pushUrl: null }); return null;
      case 'remote_set_url': { const r = (window.__remotes ||= []).find((x) => x.name === args.name); if (r) r.url = args.url; return null; }
      case 'remote_fetch': {
        if (window.__hold) { await new Promise((r) => { window.__release = r; }); throw { code: 'err.git.cancelled', params: {} }; }
        return null;
      }
      case 'cancel_network': if (window.__release) window.__release(); return null;
      case 'clone_repository': {
        if (window.__hold) { await new Promise((r) => { window.__release = r; }); throw { code: 'err.git.cancelled', params: {} }; }
        if (window.__cloneFail) throw { code: 'err.clone.destNotEmpty', params: { detail: args.dest } };
        return { root: args.dest, name: args.dest.split('/').pop() };
      }
      case 'init_repository': return { root: args.path, name: args.path.split('/').pop() };
      case 'remote_pull': {
        if (window.__diverged && args.mode === 'fastForwardOnly') throw { code: 'err.pull.diverged', params: { detail: 'main' } };
        return window.__outcome || 'done';
      }
      case 'branch_set_upstream': {
        const b = (window.__refs ||= JSON.parse(JSON.stringify(F.refs))).branches.find((x) => x.name === args.name);
        if (b) { b.upstream = args.upstream; b.gone = false; }
        return null;
      }
      case 'remote_push_target': return window.__pushTarget || null;
      case 'remote_push': if (window.__pushFail) throw { code: 'err.git.failed', params: { code: '1', stderr: window.__pushFail } }; return null;
      case 'remote_push_to': case 'remote_push_tag': case 'remote_delete_branch': case 'remote_delete_tag': case 'askpass_answer': return null;
      case 'submodules_list': return JSON.parse(JSON.stringify(window.__submodules || []));
      case 'submodule_update': case 'submodule_advance':
        for (const m of window.__submodules) if (!args.path || m.path === args.path) { if (m.state === 'moved' && window.__status) window.__status.entries = window.__status.entries.filter((e) => e.path !== m.path); m.head = cmd === 'submodule_update' ? m.recorded : 'e'.repeat(40); m.state = m.head === m.recorded ? 'current' : 'moved'; }
        return null;
      case 'submodule_remove': window.__submodules = window.__submodules.filter((m) => m.path !== args.path); return null;
      case 'submodule_sync': case 'submodule_add': return null;
      case 'operation_state': return window.__op || null;
      case 'merge_message': return "Merge branch 'other'\\n\\nExtra line";
      case 'conflict_read': return window.__conflict;
      case 'conflict_resolve': case 'conflict_resolve_whole': {
        window.__status = { ...window.__status, entries: window.__status.entries.filter((e) => e.path !== args.path) };
        return null;
      }
      case 'rebase_plan': return window.__plan || [
        { oid: 'a'.repeat(40), subject: 'first', message: 'first body' },
        { oid: 'b'.repeat(40), subject: 'second', message: 'second' },
        { oid: 'c'.repeat(40), subject: 'third', message: 'third' },
      ];
      case 'rebase_interactive': return window.__outcome || 'done';
      case 'cherry_pick_many': return 'done';
      case 'merge_branch': case 'rebase_onto': case 'operation_skip': return window.__outcome || 'done';
      case 'operation_continue': window.__op = null; return 'done';
      case 'operation_abort': window.__op = null; window.__status = { ...window.__status, entries: [] }; return null;
      case 'plugin:window|is_maximized': return false;
      case 'plugin:event|listen': (window.__listeners[args.event] ||= []).push(args.handler); return args.handler;
    }
    return null;
  },
};
window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
"""
