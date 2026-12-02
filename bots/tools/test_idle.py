#!/usr/bin/env python3
"""Unit tests for idle.py's classification and census (no pods needed): python3 bots/tools/test_idle.py"""
import importlib.util, pathlib, unittest

spec = importlib.util.spec_from_file_location("idle", pathlib.Path(__file__).with_name("idle.py"))
idle = importlib.util.module_from_spec(spec); spec.loader.exec_module(idle)
STANDING = {"Crafter", "Cook"}
T = 3600


def r(name, job="Fisher", online=True, paused=False, idle_s=0, for_s=0):
    return {"name": name, "job": job, "online": online, "paused": paused, "idle_s": idle_s, "for_s": for_s, "state": "walk", "site": "x"}


class Idle(unittest.TestCase):
    def st(self, rec): return idle.classify(rec, STANDING, T)[0]

    def test_statuses(self):
        self.assertEqual(self.st(r("a", idle_s=600)), "producing")
        self.assertEqual(self.st(r("a", idle_s=T)), "idle-online")
        self.assertEqual(self.st(r("a", online=False, idle_s=3 * T)), "offline")
        self.assertEqual(self.st(r("a", online=False, for_s=2 * T)), "offline")   # never progressed: for_s
        self.assertEqual(self.st(r("a", online=False, idle_s=120)), "producing")  # a short relog
        self.assertEqual(self.st(r("a", paused=True, online=False, idle_s=9 * T)), "paused")

    def test_standing_is_exempt_but_counted(self):
        pods = {"swarm-0": idle.census("swarm-0", [r("c", "Crafter", idle_s=9 * T), r("f", idle_s=2 * T), r("g", online=False, idle_s=5 * T)], STANDING, T)}
        self.assertEqual([b["status"] for b in pods["swarm-0"]], ["standing", "idle-online", "offline"])
        self.assertEqual([b["name"] for b in idle.unproductive(pods)], ["f", "g"])
        self.assertEqual(idle.by_job(idle.unproductive(pods)), "Fisher 2")

    def test_minutes_and_site(self):
        b = idle.census("p", [r("f", idle_s=95 * 60)], STANDING, T)[0]
        self.assertEqual((b["min"], b["pod"], b["site"]), (95, "p", "x"))


if __name__ == "__main__":
    unittest.main()
