#!/usr/bin/env python3
"""Tests for triage.py's classes and fixes.py's --match (no pod, no db).  python3 bots/tools/test_triage.py"""
import importlib.util, os, unittest

os.environ["RSARMY_LOCAL"] = "1"  # podrun.dispatch: run here, never stream into the pods
HERE = os.path.dirname(os.path.abspath(__file__))
def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, f"{name}.py"))
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
T = load("triage")
F = load("fixes")


def klass(line):
    return T.klass(T.who_body(line)[1])


class Classes(unittest.TestCase):
    def test_login_outage_lines(self):
        self.assertEqual(klass("Ann Delver: login timed out after 30 s"), "login-timeout")
        self.assertEqual(klass("Ann Delver: read login response: unexpected end of file; retrying"), "login-timeout")
        self.assertEqual(klass("Ann Delver: read login response: early eof; retrying"), "login-timeout")
        self.assertEqual(klass("Ann Delver: login failed: 5 (already logged in); retrying"), "login")

    def test_login_down_is_the_pods(self):
        line = "LOGIN DOWN: 412 waiting, 0 ok in 125 s, last: login timed out after 30 s"
        self.assertEqual(T.who_body(line, "LOGIN DOWN"), (T.POD, line))
        self.assertEqual(klass(line), "login-down")
        self.assertEqual(T.SEV["login-down"], 5)
        self.assertIsNone(klass("LOGIN UP after 80 s"))

    def test_panic(self):
        self.assertEqual(klass("Ivo Hewer: PANIC (index out of bounds: the len is 3 but the index is 7); restarting the bot"), "panic")
        # its text may hold another class's words: panic still wins
        self.assertEqual(klass("Ivo Hewer: PANIC (walk near 1,2 timed out); restarting the bot"), "panic")
        self.assertEqual(T.SEV["panic"], 4)

    def test_bank_info_lines_are_not_failures(self):
        self.assertIsNone(klass("Mae Steel: QUEST death_plateau bank: [Deposit(995)] (inv 3/28, food 0)"))
        self.assertIsNone(klass("Mae Steel: Duelist FOOD from own bank: 379 to 10 (low; desks: x)"))
        self.assertIsNone(klass("Tom Courier: FOOD bank: 40 notes in at the edgeville desk (stock 300)"))
        self.assertIsNone(klass("Lou Runner: LOOT RUNNER bank: depositing 3 kinds (12 items) at Edgeville"))
        self.assertEqual(klass("Mae Steel: FAIL bank: withdraw 379 timed out (open true, bank has 0)"), "bank")
        self.assertEqual(klass("Mae Steel: QUEST x STUCK at stage 2. Why: the bank has no 1925"), "quest-stuck")

    def test_travel_and_names_still_parse(self):
        self.assertEqual(T.who_body("TRAVEL Ann Delver: 1,3200,3200>2,3210,3210 ok")[0], "Ann Delver")
        self.assertEqual(T.who_body("no name here", "x"), ("x", "no name here"))


class Match(unittest.TestCase):
    def test_no_match_counts_everything(self):
        self.assertTrue(F.matches({"sha": "a"}, "anything"))
        self.assertTrue(F.matches({"sha": "a", "match": ""}, None))

    def test_match_narrows(self):
        smith = {"sha": "439f957", "class": "desk-fail", "match": r"desk (anvil|smith)"}
        self.assertTrue(F.matches(smith, "desk anvil: trade with Ada Smith closed without the load"))
        self.assertFalse(F.matches(smith, "desk qm_iron: trade with Ada Smith closed without the load"))
        self.assertFalse(F.matches(smith, "desk ware_in: trade with Ada Smith timed out (20 s)"))
        self.assertFalse(F.matches(smith, None))


if __name__ == "__main__":
    unittest.main()
