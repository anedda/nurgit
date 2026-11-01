#!/usr/bin/env python3
"""Makes a big repository to try NurGit on: thousands of commits, dozens of branches, merges, tags, stashes.

    python3 tools/bigrepo.py DEST [--commits 5000] [--branches 60] [--authors 12] [--seed 1]

The history is written with `git fast-import` (a few seconds for thousands of commits), so it needs only `git`. It is
invented but it has the shapes of a real project:

- a main line, and topic branches that leave it from commits of the last weeks, get commits of their own and, most of
  them, come back in a merge commit; the others stay open (some of them with a copy on the remote);
- branch names in folders (`feature/`, `fix/`, `user/<name>/`, `release/`) and with a common prefix (`wip-`, `old-`);
- several authors, dates spread over about three years, messages with a type (`feat:`, `fix:`...) and sometimes a body;
- tags (some of them annotated), a remote `origin` that is a little behind (no server: the address is not real);
- three stashes, and a working tree with a staged change, a modified file and a new one.

Same arguments and same `--seed`, same repository (hashes included).
"""
import argparse
import os
import random
import subprocess
import sys

WORDS = ("parser cache index render layout queue stream socket worker router token session config logger metric plugin "
         "schema widget filter buffer driver sync merge theme locale export import shader mesh audio video input form "
         "table chart report backup restore deploy build test lint format docs api cli ui core net io auth cors retry "
         "limit batch pool timer clock alarm notify mail print scan search sort group page scroll zoom drag drop").split()
AUTHORS = ("Ada Lovelace|Grace Hopper|Alan Turing|Linus Torvalds|Margaret Hamilton|Dennis Ritchie|Barbara Liskov|"
           "Ken Thompson|Radia Perlman|Donald Knuth|Edsger Dijkstra|Frances Allen|Tim Berners-Lee|Guido van Rossum|"
           "Anita Borg|Bjarne Stroustrup").split("|")
TYPES = ["feat", "fix", "docs", "refactor", "test", "chore", "perf", "style"]
DIRS = ["src/core", "src/ui", "src/net", "src/io", "docs", "tests", "tools", "scripts"]
EXTS = [".py", ".rs", ".ts", ".md", ".txt", ".toml"]


class Branch:
    """A topic branch while it is open: where it is, what it changed, and the commits it has."""

    def __init__(self, name, fork_mark, state, files, author):
        self.name, self.tip, self.state, self.files, self.author = name, fork_mark, state, files, author
        self.marks = []
        self.born_from = fork_mark


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("dest")
    ap.add_argument("--commits", type=int, default=5000)
    ap.add_argument("--branches", type=int, default=60)
    ap.add_argument("--authors", type=int, default=12)
    ap.add_argument("--seed", type=int, default=1)
    args = ap.parse_args()
    if os.path.exists(args.dest) and os.listdir(args.dest):
        sys.exit(f"{args.dest} is not empty")
    os.makedirs(args.dest, exist_ok=True)
    rng = random.Random(args.seed)
    people = [(n, n.lower().replace(" ", ".") + "@example.invalid") for n in AUTHORS[: max(1, min(args.authors, len(AUTHORS)))]]

    # --- the files: a few dozens, each one a list of line tokens (a line is the same until its token changes) ---
    paths = sorted({f"{rng.choice(DIRS)}/{rng.choice(WORDS)}{rng.choice(EXTS)}" for _ in range(80)})[:40]
    token = [0]

    def new_token():
        token[0] += 1
        return token[0]

    def text_of(path, tokens):
        return "".join(f"{path}:{i}: {t:06x} {WORDS[t % len(WORDS)]}\n" for i, t in enumerate(tokens)).encode()

    state0 = {p: tuple(new_token() for _ in range(rng.randint(15, 40))) for p in paths}

    def edit(tokens):
        t = list(tokens)
        for _ in range(rng.randint(1, 3)):
            t[rng.randrange(len(t))] = new_token()
        if rng.random() < 0.4 and len(t) < 160:
            t += [new_token() for _ in range(rng.randint(1, 3))]
        return tuple(t)

    # --- the stream for git fast-import ---
    out = []
    marks = [0]
    states = {}
    clock = [1_672_531_200]  # 2023-01-01
    when = lambda: clock[0]

    def tick():
        clock[0] += int(rng.expovariate(1 / (3 * 3600))) + 60

    def data(b):
        out.append(b"data %d\n" % len(b))
        out.append(b + b"\n")

    def message(kind, subject):
        body = ""
        if rng.random() < 0.18:
            body = "\n\n" + " ".join(rng.choice(WORDS) for _ in range(rng.randint(8, 30))).capitalize() + ".\n"
            if rng.random() < 0.4:
                body += "\nRefs #%d" % rng.randint(10, 4000) + "\n"
        return f"{kind}: {subject}{body}".encode() if kind else f"{subject}{body}".encode()

    def commit(ref, author, msg, parent, merge, changed, state):
        marks[0] += 1
        mark = marks[0]
        name, email = author
        out.append(f"commit {ref}\nmark :{mark}\nauthor {name} <{email}> {when()} +0000\ncommitter {name} <{email}> {when()} +0000\n".encode())
        data(msg)
        if parent:
            out.append(f"from :{parent}\n".encode())
        if merge:
            out.append(f"merge :{merge}\n".encode())
        for p in changed:
            out.append(f"M 100644 inline {p}\n".encode())
            data(text_of(p, state[p]))
        out.append(b"\n")
        states[mark] = state
        return mark

    def subject():
        return f"{rng.choice(['add', 'update', 'remove', 'rename', 'simplify', 'handle', 'cover', 'speed up', 'document'])} " \
               f"{rng.choice(WORDS)} {rng.choice(WORDS)}"

    def branch_name(taken):
        for _ in range(100):
            kind = rng.random()
            w = f"{rng.choice(WORDS)}-{rng.choice(WORDS)}"
            if kind < 0.45:
                n = f"feature/{w}"
            elif kind < 0.65:
                n = f"fix/{w}"
            elif kind < 0.70:
                n = f"hotfix/{w}"
            elif kind < 0.76:
                n = f"release/{rng.randint(1, 4)}.{rng.randint(0, 9)}"
            elif kind < 0.88:
                n = f"user/{rng.choice(people)[0].split()[0].lower()}/{w}"
            else:
                n = f"{rng.choice(['wip', 'old', 'try'])}-{w}"
            if n not in taken:
                return n
        raise RuntimeError("no name")

    # --- the main line, and the branches that leave it and come back ---
    root = commit("refs/heads/main", people[0], b"chore: first commit", None, None, paths, dict(state0))
    main_marks = [root]
    main_tip, main_state = root, dict(state0)
    active, names, branch_marks, tags = [], set(["main"]), {}, []
    made, created = 1, 0
    tick()
    while made < args.commits:
        tick()
        # The branches are born evenly along the history, so that the asked number is there at the end.
        create_p = min(0.08, (args.branches - created) / max(1, args.commits - made) * 1.6)
        if created < args.branches and rng.random() < create_p:
            # a new branch: it leaves a commit of the last weeks of the main line
            back = min(len(main_marks) - 1, int(rng.expovariate(1 / 25)))
            fork = main_marks[-1 - back]
            name = branch_name(names)
            names.add(name)
            created += 1
            owner = rng.choice(people)
            files = set(rng.sample(paths, rng.randint(3, 6)))
            b = Branch(name, fork, dict(states[fork]), files, owner)
            active.append(b)
            branch_marks[name] = b.marks
            target = b  # its first commit is made now
        elif active and rng.random() < 0.012 and any(len(b.marks) >= 2 for b in active):
            b = rng.choice([b for b in active if len(b.marks) >= 2])
            active.remove(b)
            if rng.random() < 0.2:
                continue  # left open
            merged = dict(main_state)
            changed = [p for p in b.files if b.state[p] != merged[p]]
            for p in changed:
                merged[p] = b.state[p]
            kind = rng.random()
            msg = (f"Merge branch '{b.name}'" if kind < 0.7 else f"Merge pull request #{rng.randint(10, 3999)} from {b.name}").encode()
            main_tip = commit("refs/heads/main", rng.choice(people), msg, main_tip, b.tip, changed, merged)
            main_state = merged
            main_marks.append(main_tip)
            made += 1
            continue
        elif active and rng.random() < 0.45:
            target = rng.choice(active)
        else:
            target = None
        if target is None:
            author = rng.choice(people)
            state = dict(main_state)
            changed = rng.sample(paths, rng.randint(1, 3))
            for p in changed:
                state[p] = edit(state[p])
            main_tip = commit("refs/heads/main", author, message(rng.choice(TYPES), subject()), main_tip, None, changed, state)
            main_state = state
            main_marks.append(main_tip)
            if len(main_marks) % 350 == 0:
                tags.append((f"v{len(tags) // 4 + 1}.{len(tags) % 4}.0", main_tip))
        else:
            b = target
            author = b.author if rng.random() < 0.75 else rng.choice(people)
            state = dict(b.state)
            changed = rng.sample(sorted(b.files), rng.randint(1, min(3, len(b.files))))
            for p in changed:
                state[p] = edit(state[p])
            b.tip = commit(f"refs/heads/{b.name}", author, message(rng.choice(TYPES), subject()), b.tip, None, changed, state)
            b.state = state
            b.marks.append(b.tip)
        made += 1
    # the branches still open, and the ones that were left: their commits
    open_branches = list(active)
    for t_name, t_mark in tags:
        if sum(map(ord, t_name)) % 2 == 0 or t_name.endswith(".0.0"):
            n, e = rng.choice(people)
            out.append(f"tag {t_name}\nfrom :{t_mark}\ntagger {n} <{e}> {when()} +0000\n".encode())
            data(f"Release {t_name}".encode())
        else:
            out.append(f"reset refs/tags/{t_name}\nfrom :{t_mark}\n\n".encode())
    # copies on the remote: some of the branches (the ones that exist as refs), and the main line a little behind
    refs_of_branches = [n for n in names if n != "main"]
    for n in sorted(refs_of_branches):
        if rng.random() < 0.4:
            out.append(f"reset refs/remotes/origin/{n}\nfrom :{rng.choice(branch_marks.get(n, [main_tip]))}\n\n".encode())
    out.append(f"reset refs/remotes/origin/main\nfrom :{main_marks[-1 - min(3, len(main_marks) - 1)]}\n\n".encode())
    out.append(b"done\n")

    env = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull}
    def git(*a, env_extra=None):
        return subprocess.run(["git", "-C", args.dest, *a], check=True, env={**env, **(env_extra or {})}, capture_output=True, text=True)

    git("init", "-q", "-b", "main")
    subprocess.run(["git", "-C", args.dest, "fast-import", "--quiet", "--done"], input=b"".join(out), check=True, env=env)
    git("symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")
    git("config", "remote.origin.url", "https://example.invalid/big/project.git")
    git("config", "remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")
    git("checkout", "-q", "-f", "main")

    # --- stashes, and a working tree with something in it ---
    me = {"GIT_AUTHOR_NAME": "Ada Lovelace", "GIT_AUTHOR_EMAIL": "ada.lovelace@example.invalid",
          "GIT_COMMITTER_NAME": "Ada Lovelace", "GIT_COMMITTER_EMAIL": "ada.lovelace@example.invalid"}
    for i, note in enumerate(["half done: the parser", "try the new layout", "before the release"]):
        p = os.path.join(args.dest, paths[i * 7])
        with open(p, "a") as f:
            f.write(f"# stash {i}: {note}\n")
        git("stash", "push", "-q", "-m", note, env_extra=me)
    with open(os.path.join(args.dest, paths[3]), "a") as f:
        f.write("# staged change\n")
    git("add", paths[3])
    with open(os.path.join(args.dest, paths[11]), "a") as f:
        f.write("# change not staged yet\n")
    with open(os.path.join(args.dest, "scratch-notes.txt"), "w") as f:
        f.write("notes that no commit has\n")

    count = git("rev-list", "--branches", "--remotes", "--tags", "--count").stdout.strip()
    heads = len(git("for-each-ref", "refs/heads", "--format=x").stdout.split())
    remote = len(git("for-each-ref", "refs/remotes", "--format=x").stdout.split())
    tags_n = len(git("for-each-ref", "refs/tags", "--format=x").stdout.split())
    merges = git("rev-list", "--branches", "--remotes", "--tags", "--merges", "--count").stdout.strip()
    print(f"{args.dest}\n  {count} commits ({merges} merges), {heads} local branches ({len(open_branches)} still open), "
          f"{remote} remote ones, {tags_n} tags, 3 stashes, {len(people)} authors")


if __name__ == "__main__":
    main()
