---
name: coolapk-search
description: 使用 coolapk-cli 搜索酷安帖子、用户、话题和应用，并读取原帖、评论或相关动态；在用户要求查找酷安内容时使用。
---

# 酷安搜索

使用本项目的 `coolapk` 命令完成查询。优先使用 PATH 中已安装的命令；在本仓库开发时可用 `./target/release/coolapk`、`./target/debug/coolapk`，或 `cargo run --locked --`。尚未安装时使用 `cargo install coolapk-cli --locked`，需要 Rust 1.99 或更新版本。先用所选入口的 `--help` 确认可用参数。

## 查询与阅读

```sh
coolapk search '关键词' --type feed --page 1
coolapk search '用户名' --type user
coolapk search '话题名' --type feedTopic
coolapk search '应用名' --type app
coolapk feed 123456 --no-replies
coolapk replies 123456 --hot
coolapk user 123456 --feeds --page 1
coolapk topic '手机摄影' --feeds --page 1
```

- 根据用户问题选择搜索类型和关键词；结果不足时换词或翻页，不把第一页当作全部结果。页码从 1 开始。
- 按作者读取历史时，保存页码与实际返回的首尾帖子 ID；`user UID --feeds` 可用 `--first-item ID --last-item ID` 显式传递分页游标。先以当前 `--help` 核对已安装版本是否支持。空页不证明完整历史已遍历，仍需对照主页数量及可见范围；不要猜测游标或把访问限制当成已完成。
- 搜索列表可能只有摘要。需要完整正文时用返回的帖子 ID 查询 `feed`；默认同时读取评论，不需要评论时加 `--no-replies`。按需用 `replies ID --page N` 查询评论。
- 列表中可能有 card 及嵌套 entities，先检查实际 JSON；不要假设每项都是帖子或沿用其他客户端的字段结构。
- 默认输出精简 JSON；`--raw` 保留 API data 中的空字段，`--pretty` 只影响排版。保留图片 URL，不把图片链接当成已阅读图片的证据。
- 正文中的链接可能是 HTML 的 `href`，显示文字只有“查看链接”。提取实际目标地址；回答时给出原帖链接 `https://www.coolapk.com/feed/<ID>`，区分原帖事实、评论观点与自己的推断。

## 访问条件与失败处理

公开查询也需要先初始化 APK 鉴权数据。若错误明确提示 `auth --extract`，使用用户提供的酷安 APK，按其实际版本运行：

```sh
coolapk auth --extract /path/to/coolapk.apk --app-version VERSION --version-code CODE
```

已有配置直接复用。确实需要登录时先用 `coolapk whoami --online` 检查；连接了已授权、已 Root 且登录酷安的手机时可用 `coolapk login --adb`。其他登录方式和环境要求见本仓库 README 或 `coolapk login --help`。不输出 Cookie、Token、OAID 或完整设备码。

成功 JSON 在 stdout，运行错误 JSON 在 stderr，参数用法错误可能是文本；结合退出码判断结果。验证码、设备异常或网络错误不等于“没有搜索结果”，应明确报告失败原因。搜索任务本身不包含发帖、点赞、回复或关注授权。
