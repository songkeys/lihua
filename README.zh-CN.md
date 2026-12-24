<p align="center"><img src="assets/icon.svg" width="120" alt=""></p>
<h1 align="center">Lihua</h1>
<p align="center">一个你和 Agent 一起用的邮件客户端</p>
<p align="center"><a href="README.md">English</a> · 中文</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/inbox-dark.zh.png">
  <img src="docs/images/inbox-light.zh.png" alt="Lihua 的收件箱：人写来的信在上面，机器发来的收成一行，右边打开了一封信，下面是 Agent 起草的回信">
</picture>

所有邮箱收进同一个收件箱。一封信只有三个去处：收件箱、稍后、已处理。处理完，它就不在眼前了。

Agent 通过 `lihua` 命令使用同一份邮件。Claude Code、Codex，或任何能执行命令、支持 MCP 的 Agent，都可以替你读信、整理、起草。它们能做到哪一步由你定，做过的事都能撤销，没有你点头，不会有一封信用你的名字寄出去。

名字来自英语试卷上的“假定你是李华”。以前是大家替李华写信，现在 Lihua 替你写，你来批准。它也是狸花猫的狸花。

## 它能做什么

- **先看人写的信。** 人写来的排在上面，订阅、账单、通知收成底下一行，按一下就能全部处理掉。验证码直接点按复制。
- **陌生人先等着。** 第一次来信的人，由你决定收不收。
- **稍后再说。** 推迟的信到你选的那天会回来，中途有人回信就提前回来。
- **信好读。** 所有邮件用同一套字体和合适的行宽排版。想看发件人的原始排版，点一下就有：不运行脚本，你不要求就不加载网络图片。
- **写信**支持格式和附件，可以现在发，也可以定在周五下午三点发，发出后还有几秒可以撤回。对方写到你的哪个地址，回信就从哪个地址发。
- **搜索**所有邮件：`from:lin has:file newer_than:30d`。以前的邮件会在后台陆续收齐，从最近的开始。
- 常用操作都有按键，不常用的在 ⌘K 里。用触控板的话，双指横扫一封信：往右是处理完，往左是稍后再看。
- 中文和英文，浅色和深色。

## 目前的进度

还很早期，目前在 macOS 上运行。它用 IMAP 和 SMTP 登录，Gmail、iCloud、Fastmail、Yahoo、QQ 邮箱、163 和大多数邮箱都可以，需要先在邮箱网站上为它单独生成一个密码（授权码）。收发信在真实的服务器软件和仿 Gmail、仿 QQ 邮箱的服务器上测过，但还没有用这些邮箱的真实账户试过，所以先别卸载你现在的客户端。

还没有的：

- Outlook.com 和 Microsoft 365：它们只允许应用通过自己的登录页授权
- Windows 和 Linux：所有测试在这两个系统上都能通过，包括 App 自己的，只是还没有人看过窗口在那边的样子
- 现成的安装包：目前要自己编译
- 手机版
- 自己建的文件夹：目前只收取收件箱、归档和已发送里的邮件
- 官方服务器，给不想自己搭的人用：App 里已经列出来，标着“即将上线”
- 把已经在 Lihua 里的邮件搬到服务器上：目前要先移除账户，再到服务器上重新添加
- 从别的 App 里点 `mailto:` 链接打开 Lihua：写 App 用的框架 [Native Shell](https://nsh.dev) 暂时不支持

## 试一下

需要 macOS 14 以上、[nsh](https://nsh.dev) 0.11 和 [Rust](https://rustup.rs)。

```sh
git clone https://github.com/songkeys/lihua
cd lihua
scripts/package.sh --run
```

这会生成并打开 `.nsh/out/Lihua.app`，第一次编译要几分钟。欢迎页里有一个示例邮箱，不登录也能先看看。

## 和 Agent 一起用

在“设置 › Agent”里安装 `lihua` 命令，再教会你的 Agent 用它：

```sh
lihua skill install                  # Claude Code、Codex 等支持 skill 的 Agent
claude mcp add lihua -- lihua mcp    # 或者通过 MCP
```

然后就可以问它今天有哪些信要处理，或者让它告诉小林周四可以。它写好的信会在 App 里等你：直接发送、自己修改，或者附上一句话退回去让它重写。

| 权限 | Agent 能做什么 |
| --- | --- |
| 只读 | 看信、搜索 |
| 读取和整理 | 还能处理、推迟邮件，以及退订 |
| 读取、整理和起草 | 还能写信，写好后等你点头 |
| 可以直接发送 | 还能直接发信，前提是你用同一个邮箱给对方写过信 |

默认是“读取、整理和起草”。每个账户可以单独设一个更低的上限，也有一个总开关可以全部关掉。

这些权限能让守规矩的 Agent 不越界，也能让一封想把它带偏的邮件，没法通过 Lihua 造成无法挽回的后果。但它不是沙箱：以你的身份运行的程序，可以直接读硬盘上的邮件。

## 自己的服务器

单独使用时，Lihua 开着才收信、寄信。有一台服务器的话，电脑关着也照样收发，几台设备看到的都一样，Agent 也可以直接连上去工作。服务器就在 `lihua` 命令里：

```sh
cargo install --path crates/lihua-cli
lihua server run    # 监听 127.0.0.1:8420，第一次运行会打印一个邀请码
```

它只说 HTTP，前面要放一个负责 HTTPS 的东西，比如 Caddy 或 `tailscale serve`。然后在 App 里添加第一个账户，选“自建服务器”，填它的地址。之后在“设置 › 设备”里连接别的设备。

信的正文和附件在服务器上只留 30 天，可以用 `--keep` 改。更早的信，它只记得是谁、什么时候、关于什么。完整的邮件都在你自己的设备上。

这部分刚做好，只用测试邮箱在一台电脑上试过，还没有在公网上跑过。

## 邮件只属于你

邮件存在你电脑上的一个 SQLite 数据库里，直接和你的邮箱服务器收发，密码存在系统钥匙串里。选了服务器的话，它有你的邮箱密码和最近 30 天的信，管服务器的人能看到你的邮件。没有任何东西经过我们的服务器，不用注册，也不收集任何数据。

## 参与开发

```sh
nsh run                                    # 运行 App，改动即时生效
cargo test --workspace                     # 存储、邮件格式、同步和命令行的测试
LIHUA_DATA_DIR=$(mktemp -d) nsh test       # App 和引擎一起测
```

- `crates/lihua-core`：本地存储、邮件的解析和生成、搜索，以及 Agent 要遵守的规则
- `crates/lihua-sync`：IMAP、SMTP 和钥匙串，以及跟着服务器走
- `crates/lihua-server`：服务器，设备都关着时替很多人收发信
- `crates/lihua-cli`：`lihua` 命令和 MCP 服务
- `ext/lihua-native`：把引擎接进 App 的模块
- `App.tsx`、`src`、`components`、`windows`、`ui`：App 本身

[架构](docs/ARCHITECTURE.md)讲各部分怎么配合，[设计](docs/DESIGN.md)讲它为什么长这样（都是英文）。

## 许可证

Lihua 使用 [Apache License 2.0](LICENSE)。`assets/icons` 里的图标来自 [Lucide](https://lucide.dev)，沿用[它的许可证](assets/icons/LICENSE)。
