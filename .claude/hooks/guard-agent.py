#!/usr/bin/env python3
"""PreToolUse hook for the Agent tool: keep subagent spend on cheap, narrow agents (user, 2026-11-30).

Measured 11-14..11-29: Opus general-purpose owners and forks read ~10 B cache tokens. Rules:
- fork: denied. A fork inherits the whole parent context and re-reads it on every turn. Use a typed agent with a brief.
- a typed agent whose definition sets its own model (watchdog, debug, quester, web-fetch, Explore): allowed.
- any other agent (general-purpose, claude, Plan, none) must pass `model` explicitly: denied without it.
  fable: denied. opus: asks the user, because Opus is only for a design task the user named.
"""
import json, sys

TYPED = {"watchdog", "debug", "quester", "web-fetch", "Explore", "claude-code-guide", "statusline-setup"}


def decide(inp):
    """(decision, reason) for one Agent tool input; decision is None to allow."""
    t = inp.get("subagent_type") or "general-purpose"
    model = (inp.get("model") or "").lower()
    if t == "fork":
        return "deny", ("No forks (rsarmy rule): a fork re-reads the whole parent context every turn. Spawn a typed "
                        "agent (debug/quester/watchdog) or general-purpose with model='sonnet' and a short brief.")
    if t in TYPED and not model:
        return None, ""
    if not model:
        return "deny", (f"Set model explicitly for a '{t}' agent (rsarmy rule): 'sonnet' for routine work, 'haiku' for "
                        "read-only checks. Opus only for a design task the user named.")
    if model == "fable":
        return "deny", "Never run subagents on Fable (rsarmy rule). Use sonnet or haiku."
    if model == "opus":
        return "ask", "Opus subagent: allowed only for a design task the user named. Approve?"
    return None, ""


def main():
    try: data = json.load(sys.stdin)
    except ValueError: return 0
    if data.get("tool_name") != "Agent": return 0
    decision, reason = decide(data.get("tool_input") or {})
    if decision:
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": decision,
                                                 "permissionDecisionReason": reason}}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
