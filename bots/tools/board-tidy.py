#!/usr/bin/env python3
"""Tidy the Muster Board: move finished business to The Archive, pin what's live.

  bots/tools/board-tidy.py [--dry-run]

The Archive holds closed votes and answered questions; their links (#t-<id>) keep working. The Muster Hall keeps live
business only. Rerun after a vote closes: it is idempotent.
"""
import json, os, sys

sys.path.insert(0, os.path.dirname(__file__))
import board  # noqa: E402

ARCHIVE = {"name": "The Archive", "order": 9, "blurb": "Closed votes, voided votes and settled business. Read-only history."}
TO_ARCHIVE = ["the-vote", "the-vote-2", "the-vote-charter", "what-next"]   # finished: voided, closed polls, answered
PIN = {"season-1-chosen": True, "season-1-works": True, "council-1": True}  # live business in the Muster Hall


def main():
    dry = "--dry-run" in sys.argv
    st = board.state()
    docs = []
    if not any(b["id"] == "archive" for b in st["boards"]):
        docs.append({"col": "boards", "id": "archive", "data": ARCHIVE})
    for t in st["threads"]:
        data = {k: v for k, v in t.items() if k != "id"}
        new = dict(data)
        if t["id"] in TO_ARCHIVE: new.update(board="archive", sticky=False, locked=True)
        if t["id"] in PIN: new["sticky"] = PIN[t["id"]]
        if new != data:
            docs.append({"col": "threads", "id": t["id"], "data": new})
            print(f"{t['id']:22} {data['board']}{' -> ' + new['board'] if new['board'] != data['board'] else ''}"
                  f"  sticky {data.get('sticky')} -> {new.get('sticky')}  locked {data.get('locked')} -> {new.get('locked')}")
    if dry or not docs: print("nothing to change" if not docs else "(dry run)"); return
    print(board.api("import", {"docs": docs}))


if __name__ == "__main__":
    main()
