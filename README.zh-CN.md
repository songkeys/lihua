<p align="center"><img src="assets/icon.svg" width="120" alt=""></p>
<h1 align="center">Lihua</h1>
<p align="center">一个你和 Agent 一起用的邮件客户端</p>
<p align="center"><b>下载：<a href="https://github.com/songkeys/lihua/releases/latest/download/Lihua.dmg">Mac</a> · <a href="https://github.com/songkeys/lihua/releases/latest/download/Lihua-setup.exe">Windows</a> · <a href="https://github.com/songkeys/lihua/releases/latest">Linux</a></b></p>
<p align="center"><a href="README.md">English</a> · 中文</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/inbox-dark.zh.webp">
  <img src="docs/images/inbox-light.zh.webp" alt="Lihua 的窗口：最左边一条窄栏，列着信能在的每个地方；旁边是信的列表；再旁边是一封打开的信，上面有 Agent 留的便条，回信用的蓝色信纸压在信下面，右边露出后面两封信的边">
</picture>

所有邮箱收进同一个收件箱。留下的信只有三个去处：收件箱、稍后提醒、已处理。处理完，它就不在眼前了。

Agent 通过 `lihua` 命令使用同一份邮件。Claude Code、Codex，以及任何能执行命令或能用 MCP 的 Agent，都可以替你读信、整理、起草。它们能做到哪一步由你定，挪动过的信都能放回来（垃圾邮件和删除的信，要赶在你或邮箱清掉之前）；没有你点头，不会有任何信以你的名义寄出去。

名字来自英语试卷上的“假定你是李华”。以前是大家替李华写信，现在 Lihua 替你写，你来批准。它也是狸花猫的狸花。

## 它能做什么

- **先看人写的信。** 人写来的排在上面，通知和订阅分开排在下面，各露出几封，点一下就能把一类全部处理完。验证码点一下就复制。
- **一封接一封。** 总有一封信是打开的，回信就写在它下面的信纸上。处理完，下一封已经在那里了。在列表里双击一封信，它就在自己的窗口里打开。
- **一眼看出是谁。** 公司来信带着自己的图标，每个人有一枚自己的邮票，有头像就印上头像，也可以换成你给 TA 选的，你自己的那枚也一样。信里提到的人都能点开，看邮箱地址、找来往的信，或者不再收 TA 的信，也可以整个域名都不收。
- **陌生人先等着。** 第一次来信的人和订阅单独放在一起，由你决定收不收。小票、车票、验证码会直接进来。
- **会议邀请。** 什么时候、在哪里、还有谁去，一眼看清；参加、待定还是不参加，点一下就答复了，组织者的日历会收到。关于同一个会议的信都在一起。
- **稍后提醒。** 推迟的信到你选的那天会回来，中途有人回信就提前回来。寄出的信也可以：到了那天还没人回，就提醒你。
- **通知由你定。** 每个邮箱单独选：每一封信、真人来信和验证码、只要认识的人、只要重要发件人，或者不通知。你正用着李华的时候，提示就出现在它自己的窗口里。
- **置顶和文件夹**都是邮箱里的：在 Gmail 里加了星标的，在这里就是置顶的，反过来也一样。在这里新建、改名、删除文件夹，邮箱里也会跟着变。
- **信好读。** 人写来的信都用同一套字体和合适的行宽排版，订阅、车票、小票保持发件人设计的样子，两种看法随时能换。信里不运行脚本。网络图片会自动显示，不想要可以关掉；垃圾邮件、删除的信，还有等你决定收不收的信，里面的图片要你点了才显示。点一下图片，就在窗口里放大看；在 Mac 上，按一下空格就能看任何附件。一封信或整个对话都可以打印，或者存成 PDF。
- **写信**支持格式和附件，图片可以放在正文里。可以现在发，也可以定在周五下午三点发，发出后还有几秒可以撤回。来信和回信之间的分界可以拖动，想要更大的地方，就把正在写的信放进单独的窗口。对方写到你的哪个地址，回信就从哪个地址发；写新邮件默认用第一个邮箱，邮箱的顺序可以自己排。签名想要几个都行，可以带格式和图片，也可以自己写 HTML，写信时随时能换。草稿和邮箱里的是同一份：在手机上开了头，可以回到这里写完，反过来也行。
- **边打字边搜索**所有邮件。打出名字里的几个字就能选中这个人，“PDF”“3月”这样的词可以直接当条件用，也可以写 Gmail 那样的条件：`from:lin has:pdf on:2026-03`。最可能要找的排在最前面，其余从新到旧。以前的邮件会在后台陆续收齐，从最近的开始。再按一次 ⌘F，就只在打开的这封信里找。
- 常用操作都有快捷键，都能换成自己习惯的。单个字母的要在设置里打开，不常用的在 ⌘K 里。用触控板的话，双指横扫列表里的一封信：往右是处理完，往左是置顶。再扫远一点，往右是标为已读或未读，往左是删除。松手前扫回来，就什么都不做。这四下各做什么，都可以在设置里换。在 Windows 上暂时只有近的那一下。
- 中文和英文，浅色和深色，桌面有六种颜色。

## 目前的进度

还很早期。macOS、Windows 和 Linux 上都能运行，但真正天天用过的只有 macOS；另外两个系统上所有测试都能通过，窗口也看过，样子没问题，还装好后用测试邮箱登录过，收发过带附件的信。它用 IMAP 和 SMTP 登录，Gmail、iCloud、Fastmail、Yahoo、QQ 邮箱、163、飞书邮箱和大多数邮箱都可以，需要先让邮箱为它单独生成一个密码（授权码）。Outlook.com、Hotmail 和 Microsoft 365 则是在微软自己的页面上登录，Lihua 看不到你的密码。收发信在真实的服务器软件和仿 Gmail、仿 QQ 邮箱、仿微软的服务器上测过。真实的邮箱里，目前只有 Gmail 天天在用，Outlook.com 试过，iCloud 只试过收信，公司的 Microsoft 365 还没有试过；答复会议邀请也只在 Google 日历上试过。所以先别卸载你现在的客户端。

还没有的：

- Microsoft 365 里几个人共用的邮箱，以及世纪互联运营的中国版 Microsoft 365
- 能装进手机的版本。它已经能在 iPhone、iPad 和安卓上跑，但目前只在模拟器里试过。关着的时候，手机只让它隔一阵收一次信
- 更早的垃圾邮件和已删除的信：登录时各收最近的 500 封，之后拦下和删除的都会收进来，再早的要到邮箱网站上看
- 写信时用颜色、字体和网络图片：别的客户端里写的草稿如果带着这些，在 Lihua 里一改就没有了
- 从服务器搬回来：想重新只存在一台电脑上，目前要先解除连接，再重新添加邮箱

## 安装

- **Mac**（macOS 14 或更新，Apple 芯片和 Intel 都可以）：打开 [Lihua.dmg](https://github.com/songkeys/lihua/releases/latest/download/Lihua.dmg)，把 App 拖进“应用程序”。
- **Windows**（10 或更新，64 位；Arm 电脑要 11）：运行 [Lihua-setup.exe](https://github.com/songkeys/lihua/releases/latest/download/Lihua-setup.exe)。Windows 还不认识 Lihua，会拦一下：点“更多信息”，再点“仍要运行”。如果开着“智能应用控制”，就装不了。
- **Linux**（Ubuntu 24.04、Debian 13、Fedora 43 或更新）：到[最新版本](https://github.com/songkeys/lihua/releases/latest)里按处理器选 `.deb` 或 `.rpm` 安装，也可以直接解压 `.tar.gz`，那样要自己先装好 GTK 4.14（或更新）和 WebKitGTK 6.0。邮件只存在这台电脑上的话，邮箱密码放在 GNOME Keyring 或 KWallet 里，大多数桌面都自带其中一个。
- **没有桌面的 Linux**，比如服务器：[只装 `lihua` 命令](#只用命令行)就行。

以后会自动更新。只有用 `.deb` 和 `.rpm` 装的例外：有新版本时 Lihua 会告诉你，由你自己装。

打开后桌上有一封欢迎信，点“先用示例邮件试试”，不登录也能试一圈。

### 自己编译

需要 [Rust](https://rustup.rs) 和 nightly 版的 [nsh](https://nsh.dev)（装好后运行 `nsh upgrade --nightly`）。Windows 上还要装 Visual Studio Build Tools 和 Git Bash，Linux 上还要装 `clang`、`libgtk-4-dev`（4.14 或更新）和 `libwebkitgtk-6.0-dev`。

```sh
git clone https://github.com/songkeys/lihua
cd lihua
scripts/package.sh --run
```

这会把 Lihua 编译到 `.nsh/out` 并打开。第一次编译要等一阵，慢一点的电脑要半小时。有新版本发布时，它会自动换成那个版本；不想换，就在设置里关掉“自动更新”。

## 和 Agent 一起用

在“设置 › AI 助手”里点一下“安装”，`lihua` 命令就装好了，Claude Code、Codex 等支持 skill 的 Agent 也就知道怎么用它。通过 MCP 接入的 Agent，命令填 `lihua mcp`：

```sh
claude mcp add lihua -- ~/.local/bin/lihua mcp    # Windows 上写 lihua mcp
```

然后就可以问你的 Agent 今天有哪些信要处理，或者让它告诉小林周四可以。它写好的信会在 App 里等你：直接发送、自己修改，或者附上一句话退回去让它重写。窗口左边的机器人图标里，记着每个 Agent 读了什么、做了什么、为什么这么做。

信上方的机器人图标，可以把这封信交给 Agent：它会打开 Claude、ChatGPT、T3 Code、Grok Bot、Grok Build、GitHub Copilot、Antigravity、Conductor、Zed 或 Claude Code，并填好一句“怎么读到这封信”，你接着写想让它做什么就行。Orca、Hermes、OpenClaw 和 OpenCode 不接受别的 App 填的内容，这句话会替你复制好，粘贴过去即可。每个对话还有自己的链接，在“复制链接”里；Agent 回答时也会附上，点一下就能回到那封信。

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/answer-dark.zh.webp">
  <img src="docs/images/answer-light.zh.webp" alt="白色信纸上是来信，下面的蓝色信纸上是 Claude Code 起草的回信，可以发送、修改，或者让它重写">
</picture>

| 权限 | Agent 能做什么 |
| --- | --- |
| 只能看信 | 看信、搜索 |
| 看信、整理 | 还能处理、推迟、删除邮件，不收某人的信，以及退订 |
| 看信、整理、写草稿 | 还能写信，写好后等你点头 |
| 看信、整理、写草稿、发送 | 还能直接发信，前提是你用同一个邮箱给对方写过信 |

默认是“看信、整理、写草稿”。每个邮箱可以单独设一个更低的上限，也有一个总开关可以全部关掉。

这些权限能让守规矩的 Agent 不越界。只要没允许它直接发信，一封想把它带偏的邮件，也没法通过 Lihua 造成无法挽回的后果。但它不是沙箱：以你的身份运行的程序，可以直接读硬盘上的邮件。

## 只用命令行

`lihua` 命令不需要 App，也不需要桌面，在 Linux 服务器上一样能用，你自己用、给跑在上面的 Agent 用都行：

```sh
curl -fsSL https://github.com/songkeys/lihua/releases/latest/download/lihua-cli-linux-$(uname -m).tar.gz | sudo tar -xz -C /usr/local/bin
lihua sign-in you@gmail.com    # 登录到 lihua.app；自己的服务器用 --server 指定
lihua list
lihua skill install            # 教那台机器上的 Agent 怎么用它
```

`lihua devices add` 生成一个链接，另一台设备打开它就能用上同一份邮件；`lihua agents token hermes --level read` 生成一个令牌，Agent 拿着它，在哪儿都能到服务器上工作。这些只有你本人在终端里才能做。其他命令见 `lihua --help`。以后要更新，再运行一次第一行就行。

## 用服务器

添加第一个邮箱之前，Lihua 会先问邮件存在哪儿。推荐用官方的服务器 lihua.app：电脑关着也照样收发，几台设备看到的都一样，Agent 也可以直接连上去工作。只存在一台设备上的话，Lihua 开着才收信、寄信。窗口可以关掉：在 macOS 上它留在程序坞里，在 Windows 和 Linux 上留在托盘里。也可以自己搭一台服务器，和 lihua.app 本领一样，它就在 [`lihua` 命令](#只用命令行)里：

```sh
lihua server run    # 监听 127.0.0.1:8420，第一次运行会打印一个邀请码
```

也可以放在容器里跑，邀请码用 `docker logs lihua` 看：

```sh
docker build -t lihua https://github.com/songkeys/lihua.git
docker run -d --name lihua --restart unless-stopped -p 127.0.0.1:8420:8420 -v lihua:/data lihua
```

它只提供 HTTP，前面要放一个处理 HTTPS 的反向代理，比如 Caddy 或 `tailscale serve`。然后在 App 里添加第一个邮箱，选“自己的服务器”，填它的地址。邮件已经在 Lihua 里的话，用“设置 › 设备”里的“搬到服务器…”，整个搬过去。换一台设备时，用最早添加的那个邮箱登录（也可以是后来允许登录的邮箱），或者在这一页拿一个配对码，手机用相机扫一扫就行。

自己搭的服务器，新用户要有邀请码，用 `lihua server invite` 生成；启动时加上 `--open`，就和 lihua.app 一样对所有人开放。再加上 `--room 100`，就只对前一百个人这样。

信的正文和附件在服务器上只留 30 天，可以用 `--keep` 改。更早的信，它只记得是谁、什么时候、关于什么，还有开头几句。正文在你自己的设备上都有，附件要打开时才下载。Agent 在服务器上搜索时，更早的信由邮箱服务商去找：Gmail 和 Outlook.com 找得很好；据别人反映，QQ 邮箱、腾讯企业邮和网易做不到，这时 Agent 会得到提示。

要备份自己的服务器，先把它停掉，再复制它的数据：在容器里跑就是那个卷，否则是 `lihua server run --help` 里写的那个文件夹。加密所有密码的钥匙也在里面，所以备份要收好，或者用 `--key-file` 把钥匙放在别处。备份放回去以后，各台设备自己会发现，接着用就行，后来的信会重新收。只有定时发送的信，如果在备份之后已经寄出，会再寄一次。

这部分刚做好。测试在 Linux 上也都通过；从 2026 年 12 月底起，lihua.app 上有三个天天在用的邮箱，都是同一个人的。

## 邮件只属于你

每台设备上都有一个 SQLite 数据库，存着你的邮件。只存在一台设备上的话，邮件直接在它和你的邮箱服务器之间收发，邮箱密码（微软邮箱则是微软发给 Lihua 的登录凭证）存在系统钥匙串里，没有任何东西经过我们的服务器。选了服务器的话，不管是 lihua.app 还是自己的，密码改由它加密保存，它还有最近 30 天的信和更早的信的开头，管服务器的人能看到你的邮件。在“设置 › 设备”里，可以让它把这些全部删除。不用注册，也不收集任何数据。

有三样东西要到别处去取：有人从公司邮箱给你写信时，Lihua 从这家公司自己的网站上取它的图标；个人的头像从 Gravatar 取，很多人把头像公开放在那里，QQ 号邮箱的头像从 QQ 邮箱取；信里的网络图片和字体来自发件人存放它们的地方，对方能由此知道你什么时候看了信。Gravatar 收到的是邮箱地址的哈希值，能由此知道你和谁通信，所以它有单独的开关。设置里关掉“自动显示网络图片”，这三样就都不取了。

App 每隔几小时还会问一下 GitHub 有没有新版本。GitHub 会看到你的 IP 地址，但看不到任何和邮件有关的东西。这也可以关掉。

## 参与开发

```sh
nsh run                                                  # 运行 App，改动即时生效
cargo fmt && npx prettier@3.10.3 --write "**/*.{ts,tsx}" # 统一代码排版，CI 会检查
cargo test --workspace                                   # 存储、邮件格式、同步和命令行的测试
scripts/test.sh                                          # App 和引擎一起测
scripts/test.sh macos                                    # 只有真窗口才看得到的（或 linux、windows）
```

用 `nsh run` 打开的 App，设置里多一页“开发工具”：可以把首次使用从头走一遍，自己的邮件原样不动；可以选服务器这时怎么回应；还能预览每一种通知。打好的安装包，环境变量里有 `LIHUA_DEV` 时也有这一页。

要连真实邮件服务器的测试，不指定服务器就什么也不做；怎么指定，写在 `crates/lihua-sync/tests/servers.rs` 开头。

- `crates/lihua-core`：本地存储、邮件的解析和生成、搜索，以及 Agent 要遵守的规则
- `crates/lihua-sync`：IMAP、SMTP、Microsoft Graph 和钥匙串，以及和服务器同步
- `crates/lihua-server`：服务器，设备都关着时替很多人收发信
- `crates/lihua-cli`：`lihua` 命令和 MCP 服务
- `ext/lihua-native`：把引擎接进 App 的模块
- `App.tsx`、`src`、`components`、`windows`、`ui`：App 本身

[架构](docs/ARCHITECTURE.md)讲各部分怎么配合，[设计](docs/DESIGN.md)讲它为什么长这样（都是英文）。

## 许可证

Lihua 使用 [Apache License 2.0](LICENSE)。`assets/icons` 里的图标来自 [Lucide](https://lucide.dev)，沿用[它的许可证](assets/icons/LICENSE)。`components/light.ts` 里的哈希函数出自 Mark Jarzynski 和 Marc Olano，用的是 [MIT 许可证](components/light.LICENSE)。`crates/lihua-core/src/store/simplified.txt` 里的繁简对照表来自 [OpenCC](https://github.com/BYVoid/OpenCC)，同样是 Apache License 2.0。
