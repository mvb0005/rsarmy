#!/usr/bin/env python3
"""Tests for guard-agent.py: python3 .claude/hooks/test_guard_agent.py"""
import importlib.util, json, pathlib, subprocess, sys, unittest

HOOK = pathlib.Path(__file__).with_name("guard-agent.py")
spec = importlib.util.spec_from_file_location("ga", HOOK); ga = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ga)


class GuardAgent(unittest.TestCase):
    def d(self, **inp): return ga.decide(inp)[0]

    def test_rules(self):
        self.assertEqual(self.d(subagent_type="fork"), "deny")
        self.assertEqual(self.d(subagent_type="general-purpose"), "deny")
        self.assertEqual(self.d(), "deny")
        self.assertEqual(self.d(subagent_type="general-purpose", model="fable"), "deny")
        self.assertEqual(self.d(subagent_type="general-purpose", model="opus"), "ask")
        self.assertIsNone(self.d(subagent_type="general-purpose", model="sonnet"))
        self.assertIsNone(self.d(subagent_type="watchdog"))
        self.assertIsNone(self.d(subagent_type="debug"))
        self.assertEqual(self.d(subagent_type="debug", model="opus"), "ask")

    def test_hook_io(self):
        def run(payload):
            return subprocess.run([sys.executable, str(HOOK)], input=json.dumps(payload), capture_output=True,
                                  text=True).stdout
        out = json.loads(run({"tool_name": "Agent", "tool_input": {"subagent_type": "fork"}}))
        self.assertEqual(out["hookSpecificOutput"]["permissionDecision"], "deny")
        self.assertEqual(run({"tool_name": "Agent", "tool_input": {"subagent_type": "debug"}}), "")
        self.assertEqual(run({"tool_name": "Bash", "tool_input": {}}), "")


if __name__ == "__main__":
    unittest.main()
