mod api;
mod auth;
mod config;
mod device;
mod login;

use anyhow::{Context, Result};
use api::Api;
use clap::{Args, Parser, Subcommand};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::PathBuf,
};

#[derive(Parser)]
#[command(name = "coolapk", version, about = "酷安 Rust CLI · JSON output")]
struct Cli {
    #[arg(long, global = true)]
    pretty: bool,
    #[arg(long, global = true, help = "保留 API data 中的空字段")]
    raw: bool,
    #[arg(long, global = true)]
    config_dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}
#[derive(Args)]
struct Page {
    #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
    page: u32,
}
#[derive(Args)]
struct Login {
    #[arg(long, group = "mode")]
    cookie: Option<String>,
    #[arg(long, group = "mode")]
    cookie_stdin: bool,
    #[arg(long, group = "mode")]
    status: bool,
    #[arg(long, group = "mode")]
    adb: bool,
    #[arg(long, group = "mode")]
    sms: bool,
    #[arg(long)]
    phone: Option<String>,
    #[arg(long)]
    captcha: Option<String>,
    #[arg(long)]
    code: Option<String>,
    #[arg(long)]
    sessid: Option<String>,
    #[arg(long)]
    request_hash: Option<String>,
    #[arg(long)]
    validate_url: Option<String>,
    #[arg(long)]
    captcha_file: Option<PathBuf>,
    #[arg(long, default_value_t = 86)]
    country: u32,
}
#[derive(Subcommand)]
enum Command {
    #[command(about = "搜索帖子、用户、话题或应用")]
    Search {
        keyword: String,
        #[arg(long="type",default_value="feed",value_parser=["feed","user","feedTopic","app"])]
        kind: String,
        #[arg(long,default_value="feed",value_parser=["feed","trade","feedArticle"])]
        feed_type: String,
        #[arg(long, default_value = "default")]
        sort: String,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "浏览首页推荐、热门或最新动态")]
    Home {
        #[arg(long,default_value="recommend",value_parser=["recommend","hot","latest"])]
        tab: String,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "浏览主首页")]
    Main {
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "浏览热榜")]
    Hot {
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "列出全部 21 个板块")]
    Boards,
    #[command(about = "按板块 ID、页面名或 URL 浏览")]
    Board {
        board_id: String,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "浏览二手交易")]
    Secondhand {
        #[arg(long)]
        brand: Option<u64>,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "获取帖子详情及评论")]
    Feed {
        feed_id: u64,
        #[arg(long)]
        no_replies: bool,
        #[arg(long, conflicts_with = "no_replies")]
        replies: bool,
        #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(1..))]
        reply_page: u32,
        #[arg(long,default_value="feed",value_parser=["feed","trade","feedArticle"])]
        feed_type: String,
    },
    #[command(about = "独立获取评论或热门评论")]
    Replies {
        feed_id: u64,
        #[arg(long)]
        hot: bool,
        #[arg(long, default_value = "lastupdate_desc")]
        sort: String,
        #[arg(long,default_value="feed",value_parser=["feed","trade","feedArticle"])]
        feed_type: String,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "查看用户资料或动态")]
    User {
        uid: u64,
        #[arg(long)]
        feeds: bool,
        #[arg(long, conflicts_with = "feeds")]
        profile: bool,
        #[arg(long, requires = "feeds")]
        first_item: Option<u64>,
        #[arg(long, requires = "feeds")]
        last_item: Option<u64>,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "查看话题详情或动态")]
    Topic {
        tag: String,
        #[arg(long)]
        feeds: bool,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "获取应用详情")]
    App { package: String },
    #[command(about = "查看通知或未读计数")]
    Notify {
        #[arg(default_value="checkCount",value_parser=["checkCount","atMeMeFeed","atComment","comment","feedLike","contactsFollow","message"])]
        kind: String,
        #[command(flatten)]
        page: Page,
    },
    #[command(about = "管理私信会话与消息")]
    Message {
        #[command(subcommand)]
        command: Message,
    },
    #[command(about = "点赞帖子")]
    Like { feed_id: u64 },
    #[command(about = "取消帖子点赞")]
    Unlike { feed_id: u64 },
    #[command(about = "点赞评论")]
    LikeReply { reply_id: u64 },
    #[command(about = "回复帖子或评论")]
    Reply {
        target_id: u64,
        #[arg(short, long)]
        message: String,
        #[arg(long="type",default_value="feed",value_parser=["feed","reply"])]
        kind: String,
    },
    #[command(about = "关注用户")]
    Follow { uid: u64 },
    #[command(about = "取消关注")]
    Unfollow { uid: u64 },
    #[command(about = "发布动态")]
    Post {
        #[arg(short, long)]
        message: String,
        #[arg(long)]
        pic: Vec<String>,
    },
    #[command(about = "上传图片并返回 URL")]
    Upload {
        file_path: PathBuf,
        #[arg(long="dir",default_value="feed",value_parser=["feed","message"])]
        dir: String,
    },
    #[command(about = "Cookie、ADB、短信登录或查看状态")]
    Login(Login),
    #[command(about = "清除本地登录凭据和短信会话")]
    Logout,
    #[command(about = "查看本地身份或在线校验会话")]
    Whoami {
        #[arg(long)]
        online: bool,
    },
    #[command(about = "从 APK 初始化 v3 鉴权数据")]
    Auth {
        #[arg(long)]
        extract: PathBuf,
        #[arg(long)]
        device: Option<String>,
        #[arg(long,default_value=auth::VERSION)]
        app_version: String,
        #[arg(long,default_value_t=auth::CODE)]
        version_code: u64,
    },
}
#[derive(Subcommand)]
enum Message {
    List {
        #[command(flatten)]
        page: Page,
    },
    Chat {
        ukey: String,
        #[command(flatten)]
        page: Page,
    },
    Read {
        ukey: String,
    },
    Send {
        uid: u64,
        #[arg(short, long)]
        message: String,
        #[arg(long)]
        pic: Option<String>,
    },
}
fn user_query(
    uid: u64,
    page: u32,
    first_item: Option<u64>,
    last_item: Option<u64>,
) -> Vec<(String, String)> {
    let mut query = pairs(&[
        ("uid", &uid.to_string()),
        ("page", &page.to_string()),
        ("isIncludeTop", "1"),
    ]);
    if let Some(id) = first_item {
        query.push(("firstItem".into(), id.to_string()));
    }
    if let Some(id) = last_item {
        query.push(("lastItem".into(), id.to_string()));
    }
    query
}

fn pairs(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
fn boards() -> Result<Value> {
    Ok(serde_json::from_str(include_str!("boards.json"))?)
}
fn board_url(id: &str) -> Result<String> {
    let map = boards()?;
    if let Some(url) = map.get(id).and_then(|v| v.get(1)).and_then(Value::as_str) {
        return Ok(url.to_owned());
    }
    Ok(if id.contains('/') || id.starts_with('#') {
        id.into()
    } else {
        format!("/page?url={id}")
    })
}
fn identity(c: &config::Config) -> Value {
    json!({"logged_in":c.logged_in(),"uid":c.identity().0,"username":c.identity().1})
}
fn online_identity(value: &Value) -> Value {
    json!({"logged_in": true, "online": true, "uid": value.get("uid"), "username": value.get("username"), "level": value.get("level")})
}
fn run(cli: &Cli) -> Result<Value> {
    let dir = cli
        .config_dir
        .clone()
        .map(Ok)
        .unwrap_or_else(config::directory)?;
    let mut c = config::Config::load(&dir)?;
    match &cli.command {
        Command::Boards => {
            return Ok(Value::Array(
                boards()?
                    .as_object()
                    .context("invalid board catalog")?
                    .iter()
                    .map(|(id, v)| json!({"id":id,"title":v[0],"url":v[1]}))
                    .collect(),
            ));
        }
        Command::Auth {
            extract,
            device,
            app_version,
            version_code,
        } => {
            let blob = auth::extract(extract)?;
            auth::current_token(
                &blob,
                device.as_deref().unwrap_or(auth::DEVICE),
                *version_code,
            )?;
            config::private_write(&dir.join("auth_blob.bin"), &blob)?;
            if let Some(device) = device {
                c.device = device.clone();
            }
            c.app_version = app_version.clone();
            c.version_code = *version_code;
            c.save(&dir)?;
            return Ok(
                json!({"status":"ok","blob_bytes":blob.len(),"app_version":app_version,"version_code":version_code}),
            );
        }
        Command::Logout => {
            c.cookie.clear();
            c.save(&dir)?;
            for name in ["sms.json", "captcha.jpg"] {
                match std::fs::remove_file(dir.join(name)) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.into()),
                }
            }
            return Ok(json!({"status":"ok","logged_in":false}));
        }
        Command::Whoami { online: false } => return Ok(identity(&c)),
        Command::Login(options) => {
            if options.status {
                return Ok(identity(&c));
            }
            if options.sms {
                return login::Sms::load(&dir, options.sessid.as_deref())?
                    .run(options, &mut c, &dir);
            }
            let cookie = if options.adb {
                let cookie = login::adb_cookie()?;
                device::import_adb(&mut c)?;
                cookie
            } else if options.cookie_stdin {
                let mut s = String::new();
                std::io::stdin().read_to_string(&mut s)?;
                s
            } else {
                options
                    .cookie
                    .clone()
                    .context("use --cookie, --cookie-stdin, --adb, --sms or --status")?
            };
            c.set_cookie(&cookie)?;
            c.save(&dir)?;
            return Ok(identity(&c));
        }
        _ => {}
    }
    let requires_login = matches!(
        &cli.command,
        Command::Notify { .. }
            | Command::Message { .. }
            | Command::Like { .. }
            | Command::Unlike { .. }
            | Command::LikeReply { .. }
            | Command::Reply { .. }
            | Command::Follow { .. }
            | Command::Unfollow { .. }
            | Command::Post { .. }
            | Command::Upload { .. }
            | Command::Whoami { online: true }
    );
    anyhow::ensure!(
        !requires_login || c.logged_in(),
        "login required; use coolapk login --cookie-stdin"
    );
    let api = Api::new(&c, &dir)?;
    let get = |path: &str, q: Vec<(String, String)>| api.get(path, &q);
    let page_list = |url: String, page: u32| {
        get(
            "/v6/page/dataList",
            pairs(&[("url", &url), ("page", &page.to_string())]),
        )
    };
    let post = |path: &str, q: Vec<(String, String)>, data: Vec<(String, String)>, multi: bool| {
        api.post(path, &q, &data, multi)
    };
    match &cli.command {
        Command::Search {
            keyword,
            kind,
            feed_type,
            sort,
            page,
        } => get(
            "/v6/search",
            pairs(&[
                ("type", kind),
                ("feedType", feed_type),
                ("sort", sort),
                ("searchValue", keyword),
                ("page", &page.page.to_string()),
                ("showAnonymous", "-1"),
            ]),
        ),
        Command::Home { tab, page } => page_list(
            match tab.as_str() {
                "hot" => "/feed/hotList",
                "latest" => "/feed/newestList",
                _ => "/page?url=V9_HOME_TAB_FOLLOW",
            }
            .into(),
            page.page,
        ),
        Command::Main { page } => get(
            "/v6/main/indexV8",
            pairs(&[("page", &page.page.to_string())]),
        ),
        Command::Hot { page } => page_list(board_url("hot")?, page.page),
        Command::Board { board_id, page } => page_list(board_url(board_id)?, page.page),
        Command::Secondhand { brand, page } => page_list(
            format!(
                "#/feed/ershouList?{}dataListType=staggered",
                brand.map(|b| format!("brand={b}&")).unwrap_or_default()
            ),
            page.page,
        ),
        Command::Feed {
            feed_id,
            no_replies,
            reply_page,
            feed_type,
            ..
        } => {
            let feed = get("/v6/feed/detail", pairs(&[("id", &feed_id.to_string())]))?;
            if *no_replies {
                Ok(feed)
            } else {
                let replies = get(
                    "/v6/feed/replyList",
                    pairs(&[
                        ("id", &feed_id.to_string()),
                        ("page", &reply_page.to_string()),
                        ("listType", "lastupdate_desc"),
                        ("discussMode", "1"),
                        ("feedType", feed_type),
                    ]),
                )?;
                Ok(json!({"feed":feed,"replies":replies}))
            }
        }
        Command::Replies {
            feed_id,
            hot,
            sort,
            feed_type,
            page,
        } => get(
            if *hot {
                "/v6/feed/hotReplyList"
            } else {
                "/v6/feed/replyList"
            },
            pairs(&[
                ("id", &feed_id.to_string()),
                ("page", &page.page.to_string()),
                ("listType", sort),
                ("discussMode", "1"),
                ("feedType", feed_type),
            ]),
        ),
        Command::User {
            uid,
            feeds,
            profile,
            first_item,
            last_item,
            page,
        } => get(
            if *feeds {
                "/v6/user/feedList"
            } else if *profile {
                "/v6/user/profile"
            } else {
                "/v6/user/space"
            },
            user_query(*uid, page.page, *first_item, *last_item),
        ),
        Command::Topic { tag, feeds, page } => get(
            if *feeds {
                "/v6/topic/tagFeedList"
            } else {
                "/v6/topic/newTagDetail"
            },
            pairs(&[("tag", tag), ("page", &page.page.to_string())]),
        ),
        Command::App { package } => get("/v6/apk/detail", pairs(&[("id", package)])),
        Command::Notify { kind, page } => get(
            &format!("/v6/notification/{kind}"),
            pairs(&[("page", &page.page.to_string())]),
        ),
        Command::Message { command } => match command {
            Message::List { page } => get(
                "/v6/message/list",
                pairs(&[("page", &page.page.to_string())]),
            ),
            Message::Chat { ukey, page } => get(
                "/v6/message/chat",
                pairs(&[("ukey", ukey), ("page", &page.page.to_string())]),
            ),
            Message::Read { ukey } => get("/v6/message/read", pairs(&[("ukey", ukey)])),
            Message::Send { uid, message, pic } => {
                let mut data = pairs(&[("message", message)]);
                if let Some(pic) = pic {
                    data.push(("message_pic".into(), pic.clone()));
                }
                post(
                    "/v6/message/send",
                    pairs(&[("uid", &uid.to_string())]),
                    data,
                    true,
                )
            }
        },
        Command::Like { feed_id } => post(
            "/v6/feed/like",
            pairs(&[("id", &feed_id.to_string())]),
            vec![],
            false,
        ),
        Command::Unlike { feed_id } => post(
            "/v6/feed/unlike",
            pairs(&[("id", &feed_id.to_string())]),
            vec![],
            false,
        ),
        Command::LikeReply { reply_id } => post(
            "/v6/feed/likeReply",
            pairs(&[("id", &reply_id.to_string())]),
            vec![],
            false,
        ),
        Command::Reply {
            target_id,
            message,
            kind,
        } => post(
            "/v6/feed/reply",
            pairs(&[("id", &target_id.to_string()), ("type", kind)]),
            pairs(&[("message", message)]),
            false,
        ),
        Command::Follow { uid } => post(
            "/v6/user/follow",
            pairs(&[("uid", &uid.to_string())]),
            vec![],
            false,
        ),
        Command::Unfollow { uid } => post(
            "/v6/user/unfollow",
            pairs(&[("uid", &uid.to_string())]),
            vec![],
            false,
        ),
        Command::Post { message, pic } => post(
            "/v6/feed/createFeed",
            vec![],
            pairs(&[
                ("message", message),
                ("type", "feed"),
                ("is_html_article", "0"),
                ("pic", &pic.join(",")),
            ]),
            true,
        ),
        Command::Upload { file_path, dir } => api.upload(file_path, dir),
        Command::Whoami { online: true } => {
            let value = get("/v6/account/checkLoginInfo", vec![])?;
            Ok(online_identity(&value))
        }
        _ => unreachable!("local commands returned before API construction"),
    }
}
fn main() {
    let cli = Cli::parse();
    let result = run(&cli);
    let (mut value, failed) = match result {
        Ok(v) => (v, false),
        Err(e) => (json!({"error":format!("{e:#}")}), true),
    };
    if !cli.raw {
        api::compact(&mut value);
    }
    let text = if cli.pretty {
        serde_json::to_string_pretty(&value)
    } else {
        serde_json::to_string(&value)
    }
    .expect("JSON Value serializes");
    let result = if failed {
        writeln!(std::io::stderr().lock(), "{text}")
    } else {
        writeln!(std::io::stdout().lock(), "{text}")
    };
    if let Err(e) = result
        && e.kind() != std::io::ErrorKind::BrokenPipe
    {
        std::process::exit(1);
    }
    if failed {
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn user_history_cursor_is_opt_in_and_requires_feed_mode() {
        assert!(Cli::try_parse_from(["coolapk", "user", "1", "--last-item", "2"]).is_err());
        assert!(
            Cli::try_parse_from([
                "coolapk",
                "user",
                "1",
                "--feeds",
                "--first-item",
                "9",
                "--last-item",
                "2",
                "--page",
                "3"
            ])
            .is_ok()
        );
        let query = user_query(1, 3, Some(9), Some(2));
        assert!(query.contains(&("firstItem".into(), "9".into())));
        assert!(query.contains(&("lastItem".into(), "2".into())));
        assert!(
            !user_query(1, 1, None, None)
                .iter()
                .any(|(k, _)| k == "firstItem" || k == "lastItem")
        );
    }
    #[test]
    fn online_identity_never_outputs_credentials() {
        let value = online_identity(
            &json!({"uid":"123", "username":"test", "token":"secret", "refreshToken":"private", "pushId":"private"}),
        );
        assert_eq!(value["uid"], "123");
        assert!(!value.to_string().contains("secret"));
        assert!(!value.to_string().contains("private"));
    }
    #[test]
    fn cli_accepts_complete_surface() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
        for args in [
            vec!["coolapk", "search", "手机", "--type", "feedTopic"],
            vec!["coolapk", "feed", "1", "--no-replies"],
            vec!["coolapk", "message", "send", "1", "-m", "hello"],
            vec!["coolapk", "login", "--sms", "--phone", "123"],
            vec!["coolapk", "board", "digital"],
            vec![
                "coolapk",
                "post",
                "-m",
                "text",
                "--pic",
                "https://example.com/a.jpg",
            ],
        ] {
            assert!(Cli::try_parse_from(&args).is_ok(), "{args:?}");
        }
        assert!(Cli::try_parse_from(["coolapk", "home", "--page", "0"]).is_err());
        assert!(Cli::try_parse_from(["coolapk", "login", "--sms", "--adb"]).is_err());
    }
    #[test]
    fn all_boards_and_page_names_work() {
        assert_eq!(boards().unwrap().as_object().unwrap().len(), 21);
        assert_eq!(
            board_url("digital").unwrap(),
            board_url("V10_DIGITAL_HOME").unwrap()
        );
        assert_eq!(
            board_url("#/feed/ershouList?a=b").unwrap(),
            "#/feed/ershouList?a=b"
        );
    }
}
