# Lihua

一个你和 agent 一起用的邮件客户端。所有邮箱收进同一个收件箱，邮件只有三个去处：收件箱、稍后、完成。它带一个命令行，Claude Code、Codex 或别的 agent 可以替你读信、整理、写草稿。它们能做到哪一步由你定，做过的每件事都有记录、都能撤销，没有你点头，不会有一封信用你的名字发出去。

名字来自高考英语："假定你是李华"。以前大家替李华写信，现在 Lihua 替你写，你来批准。它也是狸花猫的狸花。

[English](README.md)

> 还在早期。目前在 macOS 上运行，用 [Native Shell](https://nsh.dev) 写成，之后会支持 Windows 和 Linux。

## 试一下

需要 macOS 14 以上、[nsh](https://nsh.dev) 和 Rust。

```sh
git clone https://github.com/songkeys/lihua
cd lihua
nsh run
```

欢迎页里有一个示例邮箱，不用登录账号就能先看看。

## 代码结构

- `crates/lihua-core`：引擎。本地 SQLite 存储、邮件的解析和生成、搜索，以及 agent 要遵守的规则。
- `crates/lihua-cli`：`lihua` 命令，`lihua mcp` 是 MCP 服务。
- `ext/lihua-native`：把引擎接进 App 的模块。
- `src`、`App.tsx`、`theme.json`：App 本身。

[架构说明](docs/ARCHITECTURE.md)（英文）。
