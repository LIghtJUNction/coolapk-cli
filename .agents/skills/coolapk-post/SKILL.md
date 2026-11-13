---
name: coolapk-post
description: 使用 coolapk-cli 在用户授权的酷安账号发布动态或宣传帖，上传所需图片并回读确认；在用户明确要求酷安发帖时使用。
---

# 酷安发帖

用本项目的 `coolapk` CLI 发布。优先使用 PATH 中已安装的命令；在本仓库可用 `./target/release/coolapk`、`./target/debug/coolapk`，或 `cargo run --locked --`。尚未安装时使用 `cargo install coolapk-cli --locked`，需要 Rust 1.99 或更新版本。

## 内容与授权

遵循用户指定的账号、内容、链接和公开范围。用户已经要求发布时，在其授权范围内完成文案并直接发布，不再重复索要确认。用户只要求草稿时只给草稿；本技能不提供额外发布授权。

宣传项目时核对仓库、版本、安装命令和发布链接，区分已实现功能与已实测功能，不把未完成的发布说成已上线。多行正文通过结构化进程参数传递，例如 Python `subprocess.run([binary, 'post', '-m', text], ...)`，不要把正文直接插入 shell 命令；这可避免反引号、`$()` 或引号被当作代码执行。

## 登录与设备

先运行 `coolapk whoami --online` 确认身份。已有有效配置直接复用；不要输出 Cookie、Token、OAID 或完整设备码。

新环境先从用户自行取得的 APK 初始化鉴权，版本参数必须与 APK 一致：

```sh
coolapk auth --extract /path/to/coolapk.apk --app-version VERSION --version-code CODE
coolapk login --adb
coolapk whoami --online
```

`login --adb` 需要已授权、已 Root 且已经登录酷安的手机，会导入账号 Cookie、真实设备码、机型、SDK、User-Agent 和应用版本。不能把“有 Cookie、能读取”视作“能发帖”；本项目实测曾因默认设备信息不匹配而被拒绝，导入本人手机的真实参数后发帖成功。其他登录方式见 README 或 `coolapk login --help`，不得伪造登录成功。

## 发布与确认

```sh
coolapk post -m '正文'
# 有图片时先上传，再将返回的 URL 传给 post
coolapk upload /path/to/image.png --dir feed
coolapk post -m '正文' --pic '上传返回的URL'
coolapk feed 123456 --no-replies
coolapk user 123456 --feeds --page 1
```

- 图片只上传本次用户授权公开的素材；多个图片 URL 可重复传入 `--pic`。
- 发布成功后记录返回的帖子 ID，通过 `feed ID --no-replies` 回读完整正文，核对账号、文字、图片和链接。再从该账号的动态列表确认帖子存在。
- 动态列表可能只有摘要，教程及完整链接应在详情响应中核对。正文中的外链可能转成显示为“查看链接”的 HTML 标签，应检查 `href`，不要因显示文字变化而误判链接丢失。
- 最终返回 `https://www.coolapk.com/feed/<ID>` 并说明验证结果。测试帖也是真实公开内容，不擅自删除或修改。

## 避免重复与误报

成功 JSON 在 stdout；运行错误 JSON 在 stderr 并返回非零退出码，参数错误可能是文本。不要只凭进程退出或本地“已登录”就宣布发帖成功。

超时、连接中断或响应解析失败后，先查询本人最新动态，按正文和发布时间确认是否已经发布；未查清前不再次发送。服务端明确拒绝时先修复有证据的原因，例如重新导入匹配的设备信息，然后再重试；遇到需人工完成的验证码或持续拒绝时报告具体阻碍，不反复发送。技能检查与验证本身不应额外发布测试帖。

## 评论回复与表情

需要使用或查找表情时，读取 [表情枚举参考](references/emoticons.md)，包含酷安、酷币、补充主表情、牛牛、兼容别名及系统 Emoji，并注明来源与验证范围。内置表情使用 `[名称]`，系统 Emoji 直接发送字符。

```sh
# 回复具体评论必须使用评论 ID 和 --type reply
coolapk reply COMMENT_ID --type reply -m '[受虐滑稽]'
coolapk replies FEED_ID
```

从帖子评论及嵌套 `replyRows` 中定位目标，核对用户名和原文。发布后回读，确认新评论的 `message`、`rid`、`ruid`；用户只要一个表情时正文仅发送一个表情码。超时后先回读查重，不重复发送。
