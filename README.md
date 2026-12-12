# coolapk-cli

<!-- readmeter:views -->
![README](https://github.com/LIghtJUNction/gh-readmeter/releases/download/portfolio-readmeters/repo-1456441333.gif)![README views (estimated)](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fapi.github.com%2Frepos%2FLIghtJUNction%2Fgh-readmeter%2Freleases%2Fassets%2F872076432&query=%24.download_count&label=README%20%E6%9F%A5%E7%9C%8B%E6%AC%A1%E6%95%B0%EF%BC%88%E4%BC%B0%E7%AE%97%EF%BC%89&style=flat-square&labelColor=24292f&color=087f70)
<!-- /readmeter:views -->

用 Rust 独立实现的酷安命令行客户端。只提供 CLI，不包含 MCP 服务或 Python 运行时。成功结果写入 stdout，运行错误以 JSON 写入 stderr 并返回非零退出码；参数用法错误由 clap 输出帮助文本。

## 安装

```sh
cargo install coolapk-cli --locked
coolapk --help
```

需要 Rust 1.99 或更新版本；若编译器版本过低，先执行 `rustup update stable`。发布包名为 `coolapk-cli`，安装后的命令为 `coolapk`。

也可以下载 [GitHub Release](https://github.com/LIghtJUNction/coolapk-cli/releases) 中的 Linux x86_64 二进制，或从源码安装：

```sh
git clone https://github.com/LIghtJUNction/coolapk-cli.git
cd coolapk-cli
cargo install --path . --locked
```

源码仓库固定本地已验证的 Rust 1.99.1。

## 初始化与登录

访问 API 前需要从**你自行取得的酷安 APK**提取 v3 鉴权数据。默认协议版本为 16.2.0 / 2604201，其他版本必须同时提供对应参数；不能保证后续版本协议兼容。

```sh
coolapk auth --extract /path/to/coolapk.apk
# 其他版本 / 设备
coolapk auth --extract /path/to/coolapk.apk --app-version 16.2.0 --version-code 2604201 --device '<X-App-Device>'
```

Cookie 登录（uid、token 必填，username 可选；非 ASCII 值应使用 URL 百分号编码）：

```sh
# 从标准输入读取，避免 Cookie 出现在进程参数中
coolapk login --cookie-stdin < /path/to/private-cookie.txt
coolapk login --cookie 'uid=123; username=name; token=...'
coolapk login --status
coolapk whoami --online
coolapk logout
```

ADB 登录读取已连接、已授权、已 root 手机的酷安首选项，同时导入真实设备码、OAID、机型、系统 SDK 和对应 User-Agent，避免默认设备信息与账号会话不一致。手机缺少必需参数或 APK 鉴权版本不一致时会明确报错，不保存半成品配置。不会 root 手机，也不会自动下载或拉取 APK。鉴权提取仍需先执行 `auth --extract`。

```sh
coolapk login --adb
```

短信登录分三步，验证码需用户自行识别和输入。会话在本地自动保存：

```sh
coolapk login --sms --phone <手机号>
# 打开响应中的 captcha_file，读取图形验证码
coolapk login --sms --phone <手机号> --captcha ABCD
# 收到短信后
coolapk login --sms --code 123456
```

可用 `--country` 指定区号，`--captcha-file` 指定图形验证码文件。也支持 `--sessid`、`--request-hash`、`--validate-url` 显式恢复会话。短信发送、验证码、设备校验取决于服务器当前策略，服务器拒绝时会返回错误或原始业务响应。CLI 不自动解验证码。

配置目录按 `--config-dir`、`COOLAPK_CONFIG_DIR`、`$XDG_CONFIG_HOME/coolapk-cli`、`$HOME/.config/coolapk-cli` 的顺序选择。凭据和短信会话使用原子替换写入，在 Unix 上权限为 0600；本地文件包含明文凭据。`logout` 清除 Cookie、短信会话和默认验证码图片，保留 APK 提取的协议数据。

## 命令与覆盖清单

以 [coolapk-mcp](https://github.com/Lniosy/coolapk-mcp) 的 `5cb662d36a2440ca6296b0448a7634ec98db4bb1` 公开 CLI 为基准：

| 功能 | Rust CLI |
| --- | --- |
| 四类搜索 | `search KEYWORD --type feed\|user\|feedTopic\|app` |
| 首页推荐 / 热门 / 最新 | `home --tab recommend\|hot\|latest` |
| 主首页、热榜 | `main`、`hot` |
| 21 个板块与自定义页面 | `boards`、`board digital`、`board V10_DIGITAL_HOME`、`board '/page?url=...'` |
| 二手与品牌筛选 | `secondhand --brand 1005` |
| 帖子详情、评论 | `feed ID`、`feed ID --no-replies`、`feed ID --reply-page 2 --feed-type trade` |
| 用户信息与动态 | `user UID`、`user UID --feeds` |
| 话题信息与动态 | `topic TAG`、`topic TAG --feeds` |
| 未读计数与通知 | `notify`、`notify comment` |
| 私信列表、历史、已读、发送 | `message list`、`message chat UKEY`、`message read UKEY`、`message send UID -m TEXT --pic URL` |
| 点赞、取消赞 | `like ID`、`unlike ID` |
| 回复帖子或评论 | `reply ID -m TEXT --type feed\|reply` |
| 关注、取消关注 | `follow UID`、`unfollow UID` |
| 发帖、图片 URL | `post -m TEXT --pic URL --pic URL` |
| 上传图片 | `upload FILE --dir feed\|message` |
| Cookie、ADB、短信登录与状态 | `login --cookie ...`、`login --adb`、`login --sms ...`、`login --status` |
| 新增：鉴权初始化 | `auth --extract APK` |
| 新增：独立评论、热门评论 | `replies ID`、`replies ID --hot` |
| 新增：评论点赞 | `like-reply ID` |
| 新增：应用详情、用户 profile | `app PACKAGE`、`user UID --profile` |
| 新增：动态搜索类型与排序 | `search KEYWORD --feed-type trade --sort dateline` |
| 新增：退出与服务端会话校验 | `logout`、`whoami --online` |

列表命令支持 `--page`（从 1 开始）。每个命令都可用 `--help` 查看参数。默认输出紧凑 JSON，将 picArr / pic 图片地址补充为 images 列表，并递归移除 null、空字符串、空数组和空对象；保留 0、false、图片地址及未知 API 字段。`--raw` 保留 `data` 中所有字段，`--pretty` 格式化输出。这里的 raw 指 API 的 data，不包含 HTTP 响应外壳；不承诺与 Python 的模型字段命名兼容。

```sh
coolapk search '小米 & 解锁' --page 2 --pretty
coolapk topic '手机摄影' --feeds --raw
coolapk feed 123456 --no-replies | jq .
# 历史动态游标：ID 从实际上一页结果中取得，不要猜测
coolapk user 123456 --feeds --page 3 --first-item 987654 --last-item 876543
```

`--first-item` 与 `--last-item` 仅适用于 `user --feeds`，分别传给 API 的 `firstItem` 与 `lastItem`；不提供时保留原有按页查询。页码、游标和去重进度应一起保存。接口空页只能说明该次请求没有返回内容，不能证明账号全部历史均已读取；游标不会绕过服务端的可见范围或访问限制。

## Agent 技能

仓库在 `.agents/skills/` 提供三个通用技能：

- `coolapk-search`：搜索、阅读原帖和评论，并给出来源。
- `coolapk-post`：按用户授权发布，上传图片并回读确认，超时后先查重。
- `coolapk-style`：读取本人历史，学习并使用个人写作风格。

**开源的是技能流程，不是用户的具体风格。** `coolapk-style` 将风格档案、原帖样本、证据和分析结果保存在 CLI 配置目录的 `writing-style/<UID>/` 中，置于仓库外；它们不随 Git、crates 包或 Release 分发。采集脚本会拒绝向 Git 仓库内写入私有样本。具体学习与发帖均按用户指令执行，不因安装技能而自动发生。

## 验证与限制

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

API 为非官方接口，服务器可能要求验证码或拒绝访问。帖子详情风控错误直接报告，不会把其他来源的片段冒充完整正文。鉴权默认设备标识与协议版本可能随服务端变化；写操作应使用 `login --adb` 导入本人手机的实际设备信息，并提供与 APK 对应的版本参数。

不附带用户凭据、APK 或从 APK 提取的数据。离线测试验证命令解析、JSON 错误处理、编码、凭据权限与协议算法；2026-11-13 已通过连接的真实手机验证 ADB Cookie 登录、酷安 16.6.5 / 2610162 APK 鉴权提取及服务端会话校验。已成功发布测试帖 75044317，并通过帖子详情和用户动态双重回读确认。短信登录和私信发送仍未实测。在线身份检查只输出身份字段，丢弃接口返回的 Token 等敏感字段。

## 参考与许可

本项目独立组织 Rust 代码，仅参考 coolapk-mcp 的公开命令面、端点及鉴权协议，不移植其 Python 业务代码或 MCP 架构。设备标识及板块端点作为协议互操作数据保留；出处与 MIT 声明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
