#!/usr/bin/env python3
"""The tour's films (D-210): small phone-sized copies of the films each tour page names.

    python3 scripts/wiki-films.py            # into demo/wiki, beside the wiki's data

A tour page's head names where its films are (`films: train/runs/firedog/*.mp4`, paths under any
worktree of this repo, since the films are not committed: train/runs is gitignored). Every
worktree git lists is looked in; a film found in several is counted once (its name and size). The
newest three of each page are copied small (360 lines high at most, the first 30 s, no sound,
`+faststart` so a phone plays it as it loads) as demo/wiki/film-<page>-<n>.mp4, which the game's
server sends from /lab/wiki/ as it sends the wiki's data; a copy newer than its film is kept as it
is. demo/wiki/films.json lists what was found and what was copied, for the wiki's generator. Needs
ffmpeg (on this machine already: the picture scripts under train/runs use it); without it nothing
is copied and the list says how many were found.
"""
import glob
import json
import os
import shutil
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WIKI = os.path.join(ROOT, "demo", "wiki")
SHOWN = 3


def worktrees():
    out = [ROOT]
    try:
        text = subprocess.run(["git", "-C", ROOT, "worktree", "list", "--porcelain"],
                              capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return out
    for line in text.splitlines():
        if line.startswith("worktree "):
            p = line[len("worktree "):]
            if os.path.realpath(p) != os.path.realpath(ROOT) and os.path.isdir(p):
                out.append(p)
    return out


def heads():
    for f in sorted(glob.glob(os.path.join(WIKI, "tour", "*.tour"))):
        page = "tour/" + os.path.basename(f)[:-5]
        films = []
        with open(f, encoding="utf-8") as fh:
            for line in fh:
                if not line.strip():
                    break
                k, _, v = line.partition(":")
                if k.strip() == "films":
                    films = v.split()
        yield page, films


def main():
    have_ffmpeg = shutil.which("ffmpeg") is not None
    trees = worktrees()
    pages = {}
    keep = set()
    for page, pats in heads():
        if not pats:
            continue
        found = {}
        for t in trees:
            for pat in pats:
                if ".." in pat or pat.startswith("/"):
                    continue
                for f in glob.glob(os.path.join(t, pat)):
                    if not f.endswith(".mp4") or not os.path.isfile(f):
                        continue
                    key = (os.path.basename(f), os.path.getsize(f))
                    rel = os.path.relpath(f, t)
                    if key not in found or os.path.getmtime(f) > found[key][1]:
                        found[key] = (f, os.path.getmtime(f), rel)
        newest = sorted(found.values(), key=lambda x: -x[1])[:SHOWN]
        shown = []
        for n, (src, mtime, rel) in enumerate(newest, 1):
            name = "film-%s-%d.mp4" % (page[5:], n)
            out = os.path.join(WIKI, name)
            if have_ffmpeg and not (os.path.exists(out) and os.path.getmtime(out) >= mtime
                                    and os.path.exists(out + ".from")
                                    and open(out + ".from").read() == rel):
                r = subprocess.run(["nice", "-n", "19", "ffmpeg", "-y", "-loglevel", "error", "-i", src,
                                    "-t", "30", "-vf", "scale=-2:'min(360,ih)'", "-c:v", "libx264",
                                    "-preset", "veryfast", "-crf", "31", "-pix_fmt", "yuv420p", "-an",
                                    "-movflags", "+faststart", out])
                if r.returncode != 0:
                    print("wiki-films: %s did not copy" % rel, file=sys.stderr)
                    continue
                with open(out + ".from", "w") as fh:
                    fh.write(rel)
            if os.path.exists(out):
                keep.add(name)
                shown.append({"file": name, "from": rel, "kb": os.path.getsize(out) // 1000})
        pages[page] = {"found": len(found), "films": shown}
    # (copies of films no page shows any more go)
    for f in glob.glob(os.path.join(WIKI, "film-*.mp4")):
        if os.path.basename(f) not in keep:
            os.remove(f)
            if os.path.exists(f + ".from"):
                os.remove(f + ".from")
    with open(os.path.join(WIKI, "films.json"), "w") as fh:
        json.dump({"made_by": "python3 scripts/wiki-films.py", "worktrees": len(trees), "pages": pages}, fh)
    print("wiki-films: %d pages, %d found, %d copied small" % (
        len(pages), sum(p["found"] for p in pages.values()), sum(len(p["films"]) for p in pages.values())))


if __name__ == "__main__":
    main()
