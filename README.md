# Lihua

A mail client you share with your agents. Every account in one inbox, three places for mail (Inbox, Later, Done), and a command line that lets Claude Code, Codex or any other agent read, sort and draft for you. Agents work under limits you set, everything they do is in a log you can undo, and nothing is sent in your name until you say so.

The name: for decades every Chinese student has written letters for a boy called Li Hua, because the English exam always begins "Suppose you are Li Hua". Now Lihua writes the letters, and you approve them. It is also how you say 狸花, the tabby cat.

[中文说明](README.zh-CN.md)

> Early days. The app runs on macOS and is built with [Native Shell](https://nsh.dev), so Windows and Linux are meant to follow.

## Try it

You need macOS 14 or later, [nsh](https://nsh.dev) and Rust.

```sh
git clone https://github.com/songkeys/lihua
cd lihua
nsh run
```

The welcome screen offers a sample mailbox, so you can look around without an account.

## How it is put together

- `crates/lihua-core`: the engine. A local SQLite store, reading and writing messages, search, and the rules agents work under.
- `crates/lihua-cli`: the `lihua` command, and an MCP server on `lihua mcp`.
- `ext/lihua-native`: the engine as a module the app calls.
- `src`, `App.tsx`, `theme.json`: the app.

[Architecture](docs/ARCHITECTURE.md) says how the parts work together.
