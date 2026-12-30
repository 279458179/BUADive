//! 中文（简体）语音/文字指令：把中文说法映射到本地匹配器已经认识的英文规范指令。
//!
//! Chinese writes without spaces, so unlike the other language modules this one cannot tokenize
//! on whitespace. Every lookup runs on a normalized string (full-width ASCII folded, whitespace
//! and pause punctuation removed, trailing modal particles stripped). Only the deterministic
//! local matchers read this module. The model always receives the user's own Chinese words.

/// True when `s` holds at least one CJK ideograph (Han character).
pub fn has_chinese(s: &str) -> bool {
    s.chars().any(is_han)
}

fn is_han(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2EBEF
            | 0x2F800..=0x2FA1F
    )
}

fn is_cjk_punct(c: char) -> bool {
    matches!(
        c as u32,
        0x3000..=0x303F | 0xFF01..=0xFF0F | 0xFF1A..=0xFF20 | 0xFF3B..=0xFF40 | 0xFF5B..=0xFF65
            | 0x2010..=0x2027
    ) && !c.is_ascii()
}

/// Fold full-width ASCII, lowercase it, and drop whitespace and pause punctuation.
/// A URL inside the text is kept verbatim.
pub fn normalize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_url = false;
    for ch in raw.trim().chars() {
        let ch = if ('\u{FF01}'..='\u{FF5E}').contains(&ch) {
            char::from_u32(ch as u32 - 0xFEE0).unwrap_or(ch)
        } else if ch == '\u{3000}' {
            ' '
        } else {
            ch
        };
        let ch = ch.to_ascii_lowercase();
        if in_url {
            if !ch.is_whitespace() {
                out.push(ch);
            }
            continue;
        }
        if out.ends_with("https:/") || out.ends_with("http:/") || out.ends_with("://") {
            in_url = true;
            if !ch.is_whitespace() {
                out.push(ch);
            }
            continue;
        }
        if ch.is_whitespace() {
            continue;
        }
        if matches!(
            ch,
            ',' | '.' | '!' | '?' | ';' | ':' | '…' | '~' | '"' | '\'' | '(' | ')' | '[' | ']'
                | '，' | '。' | '！' | '？' | '、' | '；' | '：' | '“' | '”' | '‘' | '’' | '（'
                | '）' | '【' | '】' | '《' | '》' | '·'
        ) {
            continue;
        }
        out.push(ch);
    }
    out.trim_matches(is_cjk_punct).to_string()
}

/// 开头的客气话、称呼与口头语，不改变请求本身。
const FRONT_FILLERS: &[&str] = &[
    "请帮我", "请你帮我", "可以帮我", "能不能帮我", "可不可以帮我", "麻烦你帮我", "麻烦帮我", "请", "麻烦你", "麻烦",
    "帮我个忙", "帮我一下", "帮我", "帮忙", "能不能", "可不可以", "可以不可以", "你可以", "你能", "我想要", "我想",
    "我要", "给我", "拜托", "那个", "这个", "嗯", "呃", "额", "啊", "喂", "你好", "嗨", "嘿", "好的", "好吧",
    "行吧", "那么就", "那就", "那", "现在", "先", "赶紧", "马上", "立刻", "快点", "稍等一下", "谢谢", "好",
];

/// 结尾的语气词。
const TRAILERS: &[&str] = &[
    "好吗", "行吗", "可以吗", "好不好", "行不行", "谢谢", "谢谢你", "多谢", "一下", "一下吧", "吧", "呀", "啊",
    "呢", "嘛", "哦", "哈", "啦", "呗", "喔", "了", "的", "地",
];

fn strip_affix<'a>(mut s: &'a str, affixes: &[&str], front: bool) -> &'a str {
    loop {
        let before = s;
        for p in affixes {
            let hit = if front { s.strip_prefix(p) } else { s.strip_suffix(p) };
            if let Some(rest) = hit {
                if !rest.is_empty() {
                    s = rest;
                    break;
                }
            }
        }
        if s == before {
            break;
        }
    }
    s
}

fn without_fillers(clean: &str) -> String {
    strip_affix(strip_affix(clean, FRONT_FILLERS, true), TRAILERS, false).to_string()
}

/// 固定说法 → 本地匹配器认识的英文规范短语。按中文长度降序排列更安全，这里由查找顺序保证：
/// 先查更长的形式（见 `phrase()`）。
const PHRASES: &[(&str, &[&str])] = &[
    ("stop", &[
        "停", "停下", "停下来", "停一下", "停停", "停止", "停止吧", "停吧", "停止操作", "停止执行", "停止运行",
        "停止任务", "别动了", "不要动了", "别动", "停手", "别弄了", "不要弄了", "别继续了", "够了", "行了",
        "可以了", "先停", "先停下", "打住", "别跑了", "不用做了", "别做了",
    ]),
    ("cancel", &["取消", "取消吧", "取消掉"]),
    ("stop everything", &[
        "全部停止", "全部取消", "停止所有", "取消所有", "停止一切", "全部取消掉", "停止所有任务", "取消所有任务",
        "全部停下来", "都停下", "全部停",
    ]),
    ("wait", &[
        "等等", "等一下", "等一等", "稍等", "稍等一下", "先等等", "先等一下", "慢着", "等会儿", "等会", "先停一下",
        "暂停", "先暂停", "缓缓", "先等", "别提了",
    ]),
    ("scratch that", &[
        "算了", "算了不要了", "不要了", "不用了", "那算了", "当没说", "当我没说", "忘了刚才", "忘记刚才", "忘掉刚才",
        "刚才不算", "算了重新来", "不要这个了", "不用做这个了", "不做了",
    ]),
    ("never mind", &["没事", "没事了", "不重要", "无所谓", "不用管了", "别管了", "没所谓", "没关系了", "不用理会"]),
    ("cancel previous task", &[
        "取消上一个任务", "取消之前的任务", "不要上一个", "别做上一个", "取消刚才那个任务", "去掉上一个", "丢掉上一个",
        "取消上一个", "撤销上一个任务",
    ]),
    ("cancel first task", &["取消第一个任务", "取消最初的任务", "不要第一个任务"]),
    ("continue", &["继续", "继续吧", "接着做", "继续做", "继续下去", "往下做", "接着来", "继续执行"]),
    ("yes", &["是", "是的", "对的", "对", "嗯", "没错", "是的呢", "是滴"]),
    ("no", &["不", "不是", "不对", "不是的", "没有", "没"]),
    ("okay", &["好", "好吧", "嗯嗯", "行吧", "可以", "ok", "okay", "欧了", "好嘞"]),
    ("go back", &[
        "返回", "后退", "回退", "返回上一页", "返回去", "退回", "往后退", "回到上一页", "回上一页", "退回上一页",
    ]),
    ("go forward", &["前进", "往前", "前进一页", "往前走"]),
    ("refresh page", &[
        "刷新", "刷新一下", "刷新页面", "重新加载", "刷新网页", "重新载入", "刷新当前页面", "重新加载页面",
    ]),
    ("close tab", &[
        "关闭标签页", "关掉标签页", "关闭这个标签页", "关闭当前标签页", "关掉这个标签页", "关掉这个标签", "关闭标签",
        "关掉标签", "关闭当前标签", "关掉当前标签页",
    ]),
    ("new tab", &[
        "新建标签页", "打开新标签页", "新标签页", "开个新标签页", "新开一个标签页", "新建一个标签页", "开个标签页",
        "新开标签页", "打开一个新的标签页", "开一个新标签页", "新建标签", "打开新标签", "新开一个标签",
    ]),
    ("next tab", &["下一个标签页", "切换到下一个标签页", "下一个标签", "切到下一个标签页", "换到下一个标签页"]),
    ("previous tab", &[
        "上一个标签页", "切换到上一个标签页", "上一个标签", "切到上一个标签页", "上一个页面标签", "切换回上一个标签页",
    ]),
    ("reopen closed tab", &[
        "恢复关闭的标签页", "重新打开刚才关的标签页", "恢复标签页", "撤销关闭标签页", "重新打开刚关闭的标签页",
        "恢复刚才关掉的标签页",
    ]),
    ("undo", &[
        "撤销", "撤销上一步", "撤销刚才的", "撤回", "撤销一下", "恢复上一步", "取消上一步", "取消刚才的操作", "回退一步",
        "撤销刚才的操作", "撤回上一步",
    ]),
    ("redo", &["重做", "恢复撤销", "重做一下", "恢复刚才撤销的", "还原重做"]),
    ("copy", &["复制", "复制一下", "复制这个", "复制它", "复制下来", "拷贝", "拷贝一下"]),
    ("paste", &["粘贴", "粘贴一下", "粘贴在这里", "粘贴到这儿", "粘贴过来", "黏贴"]),
    ("cut", &["剪切", "剪切一下", "剪掉这个", "剪切掉"]),
    ("select all", &["全选", "全部选中", "选中全部", "选择全部", "全部选择", "全部选上"]),
    ("save", &["保存", "保存一下", "保存文件", "保存这个", "存一下", "保存起来"]),
    ("zoom in", &["放大", "放大一点", "放大一下", "把画面放大", "放大页面", "放大网页", "放大屏幕"]),
    ("zoom out", &["缩小", "缩小一点", "缩小一下", "缩小页面", "缩小网页", "把页面缩小"]),
    ("reset zoom", &["恢复原大小", "重置缩放", "实际大小", "原始大小", "恢复缩放", "恢复默认缩放", "还原缩放"]),
    ("find on page", &["页面查找", "页内查找", "在页面上查找", "查找页面", "搜索页面内容", "页面内搜索", "页内搜索"]),
    ("press enter", &["按回车", "回车", "按一下回车", "确认输入", "按enter", "按下回车", "敲回车", "按回车键"]),
    ("press escape", &["按取消键", "按esc", "按退出键", "按一下esc", "按escape", "按一下取消键"]),
    ("volume up", &[
        "调高音量", "音量调高", "增大音量", "加大音量", "声音大点", "大点声", "响一点", "调大音量", "提高音量",
        "音量加", "声音调大", "把音量调大", "把音量调高", "把声音调大", "声音大一点", "声音大一点", "声音再大点",
    ]),
    ("volume down", &[
        "调低音量", "音量调低", "减小音量", "小点声", "轻一点", "音量减", "降低音量", "声音调小", "把音量调小",
        "把声音调小", "声音小一点", "声音小点", "把音量调低",
    ]),
    ("mute", &["静音", "静音吧", "关掉声音", "关闭声音", "把声音关掉", "开启静音"]),
    ("next track", &["下一首", "切到下一首", "下一首歌", "换一首", "播放下一首", "下一曲", "下一首歌吧", "切歌"]),
    ("previous track", &["上一首", "切到上一首", "上一首歌", "播放上一首", "上一曲"]),
    ("pause", &["暂停播放", "暂停视频", "暂停音乐", "暂停一下视频", "先把视频暂停"]),
    ("fullscreen", &["全屏", "全屏显示", "进入全屏", "开启全屏", "切换到全屏"]),
    ("exit fullscreen", &["退出全屏", "取消全屏", "关闭全屏", "退出全屏模式"]),
    ("minimize window", &["最小化", "最小化窗口", "把这个窗口最小化", "窗口最小化", "把窗口最小化"]),
    ("maximize window", &["最大化", "最大化窗口", "窗口最大化", "把窗口最大化", "把窗口放大到最大"]),
    ("page down", &["向下翻页", "往下翻一页", "向下翻一页", "往下翻页"]),
    ("page up", &["向上翻页", "往上翻一页", "向上翻一页", "往上翻页"]),
    ("go to top", &[
        "回到顶部", "滚动到顶部", "滚到顶部", "回到最上面", "拉到顶部", "到最上面", "回到页面顶部", "滚到最上面",
        "滚动到最上方", "回到最顶端", "滑到顶部",
    ]),
    ("go to bottom", &[
        "回到底部", "滚动到底部", "滚到底部", "拉到最下面", "到最下面", "滚到最下面", "滑到底部", "翻到底部", "划到底部",
        "滚动到最下面", "拉到最底下", "到底部",
    ]),
];

const SCROLL_VERBS: &[&str] = &[
    "滚动屏幕", "滚动页面", "滚动网页", "滚动窗口", "滚动", "滚屏", "滚一下", "滚", "滑动屏幕", "滑动", "滑屏",
    "划拉", "划", "翻动", "翻页", "翻", "下拉", "上拉",
];

const OPEN_VERBS: &[&str] = &[
    "帮我打开", "帮我启动", "帮我进入", "打开", "开启", "启动", "运行", "进入", "访问", "去看看", "看看", "调出",
    "唤起", "上", "去",
];

const SWITCH_VERBS: &[&str] = &["切换到", "切换回", "切到", "转到", "换到", "调到", "跳到"];

const RETURN_VERBS: &[&str] = &["回到", "返回到", "返回", "切回", "切回到", "换回", "退回到", "转回", "重新打开"];

/// 目标名（本地规范名）→ 中文说法。目标是网站时，`local.rs` 的站点表认识这些规范名。
const TARGETS: &[(&str, &[&str])] = &[
    // Windows 自带应用
    ("calculator", &["计算器", "计算", "计算器应用", "算数"]),
    ("notepad", &["记事本", "笔记本", "记事本应用", "文本文档"]),
    ("explorer", &[
        "文件资源管理器", "资源管理器", "文件管理器", "我的电脑", "此电脑", "电脑", "文件夹", "文件浏览器",
        "文件", "我的文档管理器",
    ]),
    ("settings", &["设置", "系统设置", "电脑设置", "windows设置", "设置界面", "设置面板"]),
    ("terminal", &["终端", "命令行", "命令提示符", "cmd", "命令行窗口", "小黑框", "终端窗口"]),
    ("powershell", &["powershell", "power shell"]),
    ("paint", &["画图", "画图板", "画图工具", "画图软件", "微软画图", "画图程序"]),
    ("task manager", &["任务管理器"]),
    ("control panel", &["控制面板"]),
    ("snipping tool", &["截图工具", "截屏工具", "截图"]),
    // 浏览器
    ("browser", &["浏览器", "默认浏览器", "网页浏览器", "我的浏览器"]),
    ("chrome", &["谷歌浏览器", "chrome", "google chrome"]),
    ("edge", &["edge", "微软浏览器", "edge浏览器"]),
    // 常用软件
    ("vscode", &["vscode", "vs code", "visual studio code", "代码编辑器"]),
    ("blender", &["blender"]),
    ("spotify", &["spotify"]),
    ("discord", &["discord"]),
    ("steam", &["steam"]),
    ("wechat", &["微信", "wechat", "weixin"]),
    ("qq", &["qq", "腾讯qq"]),
    ("dingtalk", &["钉钉", "dingding"]),
    ("feishu", &["飞书", "lark"]),
    ("wps", &["wps", "wps office", "wps文字", "wps表格", "金山文档", "金山办公"]),
    ("douyin", &["抖音", "douyin"]),
    ("kuaishou", &["快手"]),
    ("netease cloud music", &["网易云音乐", "网易云", "云音乐"]),
    ("qq music", &["qq音乐"]),
    ("jianying", &["剪映", "剪映专业版"]),
    ("baidu netdisk", &["百度网盘", "百度云盘", "百度云"]),
    ("tencent meeting", &["腾讯会议"]),
    ("wecom", &["企业微信"]),
    ("doubao", &["豆包", "豆包助手"]),
    ("xunlei", &["迅雷"]),
    ("aliyun drive", &["阿里云盘"]),
    ("bandizip", &["bandizip"]),
    ("7zip", &["7zip", "7-zip"]),
    ("wemeet", &["wemeet"]),
    // 系统文件夹
    ("downloads", &["下载文件夹", "下载", "下载目录", "下载夹", "下载的文件"]),
    ("documents", &["文档文件夹", "文档", "我的文档", "文档目录", "文档夹"]),
    ("desktop", &["桌面", "桌面文件夹", "我的桌面"]),
    ("pictures", &["图片文件夹", "图片目录", "照片文件夹", "图片", "相册", "我的图片"]),
    ("videos", &["视频文件夹", "视频目录", "视频", "我的视频"]),
    ("music", &["音乐文件夹", "音乐目录", "我的音乐"]),
    // 国外网站（沿用仓库已有站点表）
    ("youtube", &["油管", "youtube", "优兔", "优土鳖"]),
    ("google", &["谷歌", "google", "谷歌搜索"]),
    ("google docs", &["谷歌文档", "谷歌文档"]),
    ("google sheets", &["谷歌表格"]),
    ("google slides", &["谷歌幻灯片"]),
    ("google drive", &["谷歌云盘", "谷歌网盘"]),
    ("google calendar", &["谷歌日历"]),
    ("google maps", &["谷歌地图"]),
    ("gmail", &["谷歌邮箱", "gmail"]),
    ("github", &["github", "代码仓库"]),
    ("wikipedia", &["维基百科", "维基"]),
    // 中文网站（站点表见 local.rs / known_site_url）
    ("baidu", &["百度", "百度一下", "百度搜索", "百度网"]),
    ("bilibili", &["哔哩哔哩", "b站", "bilibili", "哔站", "阿b", "小破站"]),
    ("zhihu", &["知乎"]),
    ("weibo", &["微博", "新浪微博"]),
    ("taobao", &["淘宝", "淘宝网"]),
    ("tmall", &["天猫", "天猫商城"]),
    ("jd", &["京东", "京东商城"]),
    ("pinduoduo", &["拼多多"]),
    ("xiaohongshu", &["小红书"]),
    ("douban", &["豆瓣"]),
    ("netease", &["网易", "网易新闻", "网易官网"]),
    ("qq site", &["腾讯", "腾讯网", "腾讯官网"]),
    ("youku", &["优酷"]),
    ("iqiyi", &["爱奇艺"]),
    ("csdn", &["csdn"]),
    ("juejin", &["掘金"]),
    ("gitee", &["gitee", "码云"]),
    ("yuque", &["语雀"]),
    ("tencent docs", &["腾讯文档"]),
    ("amap", &["高德地图", "高德"]),
    ("baidu map", &["百度地图"]),
    ("toutiao", &["今日头条", "头条"]),
    ("12306", &["12306", "铁路12306", "火车票"]),
    ("douyin web", &["抖音网页版", "抖音网站"]),
    ("meituan", &["美团", "美团网"]),
    ("dianping", &["大众点评"]),
    ("1688", &["1688", "阿里巴巴"]),
    ("ctrip", &["携程", "携程旅行"]),
    ("pixiv", &["pixiv"]),
];

/// 结尾表示“它是个应用/页面”的词，可去掉后再查一次目标。
const TARGET_SUFFIXES: &[&str] = &[
    "应用", "软件", "电脑版", "客户端", "程序", "窗口", "页面", "网页版", "网页", "网站", "官网", "app", "app应用",
];

const TARGET_PREFIXES: &[&str] = &["一下", "这个", "那个", "我的", "电脑上的", "桌面的"];

/// 句子里的连接词：出现在目标里说明这不是单纯的“打开 X”，交给模型。
const CLAUSE_MARKERS: &[&str] = &[
    "然后", "接着", "并且", "并", "顺便", "同时", "另外", "还有", "之后", "再", "一下", "搜索", "查找", "输入",
    "点击", "帮", "把", "的", "里", "上", "中", "给", "和", "与", "或者", "还是", "怎么", "什么", "为什么",
];

fn phrase(text: &str) -> Option<&'static str> {
    for (english, forms) in PHRASES {
        if forms.iter().any(|form| text == *form) {
            return Some(english);
        }
    }
    None
}

fn without_target_prefix(mut name: &str) -> &str {
    loop {
        let before = name;
        for p in TARGET_PREFIXES {
            if let Some(rest) = name.strip_prefix(p) {
                if !rest.is_empty() {
                    name = rest;
                }
            }
        }
        if name == before {
            break;
        }
    }
    name
}

fn without_target_suffix(mut name: &str) -> &str {
    loop {
        let before = name;
        for p in TARGET_SUFFIXES {
            if let Some(rest) = name.strip_suffix(p) {
                if !rest.is_empty() {
                    name = rest;
                }
            }
        }
        if name == before {
            break;
        }
    }
    name
}

fn lookup_target(name: &str) -> Option<&'static str> {
    for (english, names) in TARGETS {
        if names.iter().any(|n| *n == name) {
            return Some(english);
        }
    }
    // 中文 ASR 的同音误识纠偏：只在本机 Qwen3-ASR 实测出现过的应用/网站名上做，且只在
    // “打开/关掉 X”这类动词后面生效，避免把普通词句改写成指令。
    for (heard, english) in MISHEARD_TARGETS {
        if *heard == name {
            return Some(english);
        }
    }
    None
}

/// (被听成的写法, 正确的英文目标)。来源：本机 Qwen3-ASR 回放实测，例如“打开微信”被识别成
/// “打开卫星”。只收录发音完全相同的常见误识，不收录语义相近词。
const MISHEARD_TARGETS: &[(&str, &str)] = &[
    ("卫星", "wechat"),
    ("威信", "wechat"),
    ("维信", "wechat"),
    ("至虎", "zhihu"),
    ("至乎", "zhihu"),
    ("只乎", "zhihu"),
    ("斗音", "douyin"),
    ("剪影", "jianying"),
    ("丁丁", "dingtalk"),
    ("钉丁", "dingtalk"),
    ("记是本", "notepad"),
];

/// The canonical target name. Known nouns become the English name every matcher understands;
/// an unknown bare Chinese name is passed through so the installed-app catalog can match it
/// (e.g. "打开剪映" → "open 剪映").
fn target(rest: &str) -> Option<String> {
    let name = without_target_prefix(rest.trim());
    if name.is_empty() || name.chars().count() > 16 {
        return None;
    }
    if let Some(english) = lookup_target(name) {
        return Some(english.to_string());
    }
    let trimmed = without_target_suffix(name);
    if let Some(english) = lookup_target(trimmed) {
        return Some(english.to_string());
    }
    // "回到顶部" / "切到最下面" 是滚动，不是打开某个应用。
    if ["顶部", "底部", "最上", "最下", "上面", "下面", "上边", "下边", "左边", "右边", "前面", "后面", "首页", "主页"]
        .iter()
        .any(|w| trimmed.starts_with(w))
    {
        return None;
    }
    // "打开设置里的蓝牙" / "打开百度搜索天气" — not a plain launch; leave it to the model.
    if trimmed.chars().count() > 8
        || CLAUSE_MARKERS.iter().any(|m| trimmed.contains(m))
        || trimmed.chars().any(|c| matches!(c, '吗' | '呢' | '吧' | '啊' | '了'))
    {
        return None;
    }
    // 流式 ASR 的中间结果经常只有半个词（如“打开至”“能把标”）。单个汉字当应用名直通，会让
    // “打开至”被当成一条完整的 `open 至` 本地指令提前派发；至少要两个字符才放行。
    if trimmed.chars().count() < 2 {
        return None;
    }
    let all_name = trimmed.chars().all(|c| is_han(c) || c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' '));
    all_name.then(|| trimmed.to_string())
}

fn scroll_amount(rest: &str) -> Option<&'static str> {
    if rest.contains("到底") || rest.contains("最下") || rest.contains("最底") || rest == "底" || rest.contains("最下面")
    {
        return Some("go to bottom");
    }
    if rest.contains("到顶") || rest.contains("最上") || rest.contains("最顶") || rest == "顶" || rest.contains("顶部")
        || rest.contains("顶端")
    {
        return Some("go to top");
    }
    let up = rest.contains('上');
    let down = rest.contains('下');
    let left = rest.contains('左');
    let right = rest.contains('右');
    if (up && down) || (left && right) {
        return None;
    }
    let page = rest.contains("一页") || rest.contains("一屏") || rest.contains("翻页");
    let a_lot = rest.contains("很多") || rest.contains("一大") || rest.contains("多一") || rest.contains("大段")
        || rest.contains("大截") || rest.contains("一直");
    let a_bit = rest.contains("一点") || rest.contains("一小") || rest.contains("稍微") || rest.contains("略微")
        || rest.contains("一点点");
    let dir = if down {
        "down"
    } else if up {
        "up"
    } else if left {
        "left"
    } else if right {
        "right"
    } else {
        return None;
    };
    if page {
        return match dir {
            "down" => Some("page down"),
            "up" => Some("page up"),
            _ => None,
        };
    }
    Some(match (dir, a_bit, a_lot) {
        ("down", true, _) => "scroll down a bit",
        ("down", _, true) => "scroll down a lot",
        ("down", _, _) => "scroll down",
        ("up", true, _) => "scroll up a bit",
        ("up", _, true) => "scroll up a lot",
        ("up", _, _) => "scroll up",
        ("left", _, _) => "scroll left",
        ("right", _, _) => "scroll right",
        _ => return None,
    })
}

fn scroll_command(text: &str) -> Option<String> {
    let mut s = text;
    if let Some(rest) = s.strip_prefix("继续") {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix("再") {
        s = rest;
    }
    let stripped = SCROLL_VERBS.iter().find_map(|v| s.strip_prefix(v));
    let (rest, had_verb) = match stripped {
        Some(rest) => (rest, true),
        None => (s, false),
    };
    // Optional object nouns after the verb: "滚动这个页面".
    let mut rest = rest;
    for noun in ["这个页面", "这个网页", "这个列表", "这个窗口", "页面", "网页", "窗口", "屏幕", "列表", "内容", "菜单", "这个"] {
        if let Some(r) = rest.strip_prefix(noun) {
            if !r.is_empty() {
                rest = r;
                break;
            }
        }
    }
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    // A hidden verb inside the direction phrase: "往下滑一点", "向上滚".
    let rest = rest.strip_suffix("滑").or_else(|| rest.strip_suffix("滚")).or_else(|| rest.strip_suffix("划")).unwrap_or(rest);
    // Without a scroll verb, only a short pure direction phrase counts ("往下", "到底部").
    if !had_verb {
        const DIR_PREFIXES: &[&str] = &[
            "向下", "向上", "往下", "往上", "向左", "向右", "往左", "往右", "到下", "到上", "到底", "到顶",
            "到最", "最上", "最下", "顶部", "底部", "下", "上", "左", "右", "开头", "结尾",
        ];
        let only_dir = rest.chars().count() <= 6
            && DIR_PREFIXES.iter().any(|p| rest.starts_with(p))
            && !rest.contains(|c: char| matches!(c, '把' | '将' | '我' | '你' | '它' | '这' | '那' | '吗' | '呢' | '在' | '的' | '了'));
        if !only_dir {
            return None;
        }
    }
    scroll_amount(rest).map(str::to_string)
}

/// "打开 https://…" / "去 www.baidu.com" — keep the URL byte-for-byte.
fn url_command(raw: &str) -> Option<String> {
    let low = raw.to_ascii_lowercase();
    let start = low
        .find("https://")
        .or_else(|| low.find("http://"))
        .or_else(|| low.find("www."))?;
    let url = raw[start..]
        .trim()
        .trim_end_matches(['。', '，', '！', '？', '.', ',', '!', '?', '；', ';', ' ', '\t', '\n']);
    if url.len() < 6 {
        return None;
    }
    let prefix = normalize(&raw[..start]);
    let wants_open = prefix.is_empty()
        || OPEN_VERBS.iter().any(|v| prefix == *v || prefix.ends_with(v))
        || prefix.contains("打开");
    wants_open.then(|| format!("open {url}"))
}

fn verb_rest<'a>(text: &'a str, verbs: &[&str]) -> Option<&'a str> {
    // Longest verb first, so "切换到" wins over "切到".
    let mut best: Option<&str> = None;
    for v in verbs {
        if text.strip_prefix(v).is_some() {
            if best.map_or(true, |b| v.chars().count() > b.chars().count()) {
                best = Some(v);
            }
        }
    }
    let _ = best?;
    let verb = best?;
    let rest = text.strip_prefix(verb)?;
    (!rest.is_empty()).then_some(rest)
}

/// The English phrase the local matchers know, if `raw` is a complete Chinese command.
pub fn command(raw: &str) -> Option<String> {
    if !has_chinese(raw) {
        return None;
    }
    if let Some(url) = url_command(raw) {
        return Some(url);
    }
    let clean = normalize(raw);
    if clean.is_empty() {
        return None;
    }
    if let Some(english) = phrase(&clean) {
        return Some(english.to_string());
    }
    let text = without_fillers(&clean);
    if text.is_empty() {
        return None;
    }
    if let Some(english) = phrase(&text) {
        return Some(english.to_string());
    }
    // Verbs win over directions: "上知乎" is "go to Zhihu", not "scroll up".
    if let Some(rest) = verb_rest(&text, RETURN_VERBS) {
        if let Some(target) = target(rest) {
            return Some(format!("go back to {target}"));
        }
    }
    if let Some(rest) = verb_rest(&text, SWITCH_VERBS) {
        if let Some(target) = target(rest) {
            return Some(format!("switch to {target}"));
        }
    }
    if let Some(rest) = verb_rest(&text, OPEN_VERBS) {
        if let Some(target) = target(rest) {
            return Some(format!("open {target}"));
        }
    }
    if let Some(scroll) = scroll_command(&text) {
        return Some(scroll);
    }
    None
}

/// Leads that decide how the rest of the sentence relates to the running task. Longer ones first.
const LEADS: &[(&str, &str)] = &[
    ("不对等等", "no, wait "),
    ("等等不对", "no, wait "),
    ("先等一下", "no, wait "),
    ("不不不", "no, "),
    ("不对", "no, "),
    ("不是", "no, "),
    ("错了", "no, "),
    ("等等", "wait "),
    ("等一下", "wait "),
    ("先别", "no, wait "),
    ("算了别弄了", "scratch that "),
    ("算了", "scratch that "),
    ("不用了", "scratch that "),
    ("忘了吧", "scratch that "),
    ("忘了这个", "scratch that "),
    ("忘掉这个", "scratch that "),
    ("把它改成", "make it "),
    ("把它换成", "make it "),
    ("把它变成", "make it "),
    ("把它改为", "make it "),
    ("把它换为", "make it "),
    ("把它调成", "make it "),
    ("把它调为", "make it "),
    ("把它设成", "make it "),
    ("把它设为", "make it "),
    ("把它的", "make its "),
    ("把它", "make it "),
    ("改成", "change the "),
    ("换成", "change the "),
    ("改为", "change the "),
    ("换为", "change the "),
    ("变成", "change the "),
    ("用这个", "use "),
    ("用", "use "),
    ("加上", "add "),
    ("添加", "add "),
    ("再加", "add "),
    ("现在", "now "),
    ("其实", "actually "),
    ("我是说", "i meant "),
    ("我是指", "i meant "),
    ("我的意思是", "i meant "),
    ("然后", "and then "),
    ("接着", "and then "),
    ("接下来", "and then "),
    ("之后再", "and then "),
    ("再", "then "),
    ("顺便", "also "),
    ("同时", "also "),
    ("另外", "also "),
    ("还有", "also "),
    ("并且", "and "),
    ("而且", "and "),
    ("但是", "but "),
    ("不过", "but "),
    ("而不是", "instead of "),
    ("而是在", "instead "),
];

/// Translate only the opening of a longer sentence: "把它改成红色" → "make it 红色".
pub fn lead(raw: &str) -> Option<String> {
    if !has_chinese(raw) {
        return None;
    }
    let clean = normalize(raw);
    if clean.is_empty() {
        return None;
    }
    let text = strip_affix(&clean, FRONT_FILLERS, true);
    // Longest opening first.
    let mut best: Option<(usize, &str, &str)> = None;
    for (zh, en) in LEADS {
        if let Some(rest) = text.strip_prefix(zh) {
            if rest.is_empty() {
                continue;
            }
            let len = zh.chars().count();
            if best.map_or(true, |(b, _, _)| len > b) {
                best = Some((len, en, rest));
            }
        }
    }
    let (_, english, rest) = best?;
    let tail = if let Some(cmd) = command(rest) {
        cmd
    } else {
        rest.to_string()
    };
    Some(format!("{english}{tail}").trim_end().to_string())
}

/// The command, or failing that the sentence with a translated opening.
pub fn interpret(raw: &str) -> Option<String> {
    command(raw).or_else(|| lead(raw))
}

const WEAK_WORDS: &[&str] = &[
    "我", "你", "您", "我们", "咱们", "请", "帮我", "麻烦", "想", "要", "这个", "那个", "一下", "就", "先", "来",
    "吧", "啊", "嗯", "额", "呃", "好", "好的", "行", "对", "是", "那", "那就", "然后", "嗯嗯", "ok", "可以",
];

/// Words that carry no request of their own.
pub fn is_filler(word: &str) -> bool {
    let w = normalize(word);
    !w.is_empty() && WEAK_WORDS.contains(&w.as_str())
}

const BARE_VERBS: &[&str] = &[
    "打开", "开启", "启动", "关闭", "关掉", "关", "点击", "点开", "点一下", "输入", "搜索", "查找", "画", "写",
    "创建", "新建", "添加", "加", "删除", "删掉", "播放", "显示", "设置", "调整", "滚动", "切换", "回到", "返回",
    "保存", "复制", "粘贴", "发送", "放大", "缩小", "运行", "登录", "注册", "进入", "访问", "去", "上", "换",
    "改", "调", "按", "说", "找", "看", "打开一下", "帮我打开", "把",
];

fn strip_trailing_fillers(text: &str) -> &str {
    strip_affix(text, TRAILERS, false)
}

fn needs_object(word: &str) -> bool {
    if let Some(rest) = word.strip_prefix("帮我") {
        if !rest.is_empty() {
            return BARE_VERBS.contains(&rest);
        }
    }
    BARE_VERBS.contains(&word)
}

/// Verbs that need an object before there is anything to do.
pub fn is_bare_verb(word: &str) -> bool {
    let w = normalize(word);
    !w.is_empty() && needs_object(&w)
}

/// The speaker paused before naming the object: "帮我打开".
pub fn is_unfinished(text: &str) -> bool {
    if !has_chinese(text) {
        return false;
    }
    let clean = normalize(text);
    let trimmed = strip_trailing_fillers(strip_affix(&clean, FRONT_FILLERS, true));
    if trimmed.is_empty() || command(text).is_some() {
        return false;
    }
    if BARE_VERBS.iter().any(|v| trimmed == *v) {
        return true;
    }
    // "我想打开" / "帮我关掉一下" — a bare verb after only weak words.
    let mut rest = trimmed;
    loop {
        let before = rest;
        for w in ["我", "你", "我们", "请", "帮我", "麻烦", "想", "要", "那就", "那", "就", "先", "现在", "再"] {
            if let Some(r) = rest.strip_prefix(w) {
                if !r.is_empty() {
                    rest = r;
                    break;
                }
            }
        }
        if rest == before {
            break;
        }
    }
    rest != trimmed && needs_object(rest)
}

/// Whether the whole text stops, pauses or drops the task.
pub fn is_control(raw: &str) -> bool {
    command(raw).is_some_and(|c| {
        matches!(
            c.as_str(),
            "stop" | "cancel" | "stop everything" | "wait" | "scratch that" | "never mind"
                | "cancel previous task" | "cancel first task"
        )
    })
}

const THANKS: &[&str] = &[
    "谢谢", "谢谢你", "多谢", "感谢", "太感谢了", "非常感谢", "十分感谢", "谢了", "谢啦", "辛苦了", "干得好",
    "干得漂亮", "漂亮", "完美", "太棒了", "太棒", "真棒", "棒极了", "很棒", "不错", "非常好", "太好了", "好极了",
    "明白了", "懂了", "知道了", "了解", "收到", "好的收到", "我明白了", "很好", "非常好谢谢", "谢谢啦",
    "好厉害", "厉害", "牛", "太强了",
];

/// "谢谢", "太棒了": courtesy that must not interrupt or extend a running task.
pub fn is_thanks(raw: &str) -> bool {
    if !has_chinese(raw) {
        return false;
    }
    let clean = normalize(raw);
    if clean.is_empty() {
        return false;
    }
    let text = without_fillers(&clean);
    THANKS.contains(&text.as_str())
}

const DESTRUCTIVE: &[&str] = &[
    "删除", "删掉", "删了", "删去", "删一下", "清空", "清掉", "格式化", "卸载", "永久删除", "移除", "丢弃",
    "清空回收站", "全部删除", "全删", "抹掉", "擦除", "重置", "注销账号", "销毁", "覆盖保存", "永久移除",
];

/// A task that deletes something must not be resumed on its own after an interruption.
pub fn is_destructive(goal: &str) -> bool {
    if !has_chinese(goal) {
        return false;
    }
    let clean = normalize(goal);
    DESTRUCTIVE.iter().any(|kw| clean.contains(kw))
}

/// 这些只在“发出去/付出去/真删掉”时才算有后果；图层顺序不算。
const HARMLESS: &[&str] = &["置于底层", "下移一层", "移到后面", "移至底层", "后移一层", "下移到底部", "放到最底层"];

const LABELS: &[&str] = &[
    "发送", "发送消息", "发送信息", "发布", "发表", "提交", "付款", "支付", "购买", "下单", "删除", "移除",
    "清空", "卸载", "注销", "转账", "汇款", "提现", "充值", "退订", "解绑", "举报", "拉黑", "确认支付",
    "确认付款", "确认下单", "确认购买", "确认删除", "立即支付", "立即购买", "立即下单", "去支付", "去结算",
    "现在支付", "结算", "发布作品", "发布视频", "发表评论", "发送评论", "发送弹幕",
];

const PREFIXES: &[&str] = &[
    "发送", "发送给", "发送到", "发布", "发表", "提交", "确认支付", "确认付款", "确认下单", "确认购买",
    "确认删除", "确认提交", "确认发送", "立即支付", "立即购买", "立即下单", "立即抢购", "去支付", "去结算",
    "去付款", "现在支付", "支付", "付款", "购买", "下单", "删除", "永久删除", "彻底删除", "清空", "卸载",
    "注销", "转账", "汇款", "提现", "充值", "退订", "解绑", "移除", "确认下单", "抢先购买", "参加", "报名",
    "领取", "确认领取", "付款给", "下单购买", "提交订单", "确认订单", "提交资料", "提交表单",
];

/// Whether clicking a control with this label leaves the computer (sends, pays, deletes).
pub fn is_consequential_label(label: &str) -> bool {
    let low = normalize(label);
    if low.is_empty() {
        return false;
    }
    if HARMLESS.iter().any(|p| low.starts_with(p)) {
        return false;
    }
    // Labels often carry an access key: "发送(S)", "删除(&D)".
    let low = low.trim_start_matches(['&', '#']).to_string();
    let bare: String = low.chars().take_while(|c| !matches!(c, '(' | '（')).collect();
    let bare = bare.trim();
    LABELS.contains(&low.as_str())
        || LABELS.contains(&bare)
        || PREFIXES.iter().any(|p| low.starts_with(p) || bare.starts_with(p))
}

/// Whether Enter in a text box with this label sends something.
pub fn is_message_field(label: &str) -> bool {
    let low = normalize(label);
    ["消息", "评论", "回复", "留言", "弹幕", "说点什么", "输入内容", "写评论", "发表评论", "输入回复", "和大家说点什么"]
        .iter()
        .any(|w| low.contains(w))
        && !is_search_field(label)
}

pub fn is_search_field(label: &str) -> bool {
    let low = normalize(label);
    ["搜索", "查找", "检索", "搜一搜"].iter().any(|w| low.contains(w))
}

const REFUSALS: &[&str] = &[
    "不", "不要", "不行", "不可以", "不是", "不对", "不能", "不用", "不需要", "别", "取消", "拒绝", "停止",
    "停", "算了", "没有", "不同意", "不允许", "禁止", "否", "不要了", "不用了", "等一下", "等等", "先停",
];

const APPROVALS: &[&str] = &[
    "好的好的", "确认支付", "确认购买", "确认删除", "确认发送", "确认提交", "同意执行", "允许访问", "允许操作",
    "允许一次", "同意一次", "好的", "好哒", "好滴", "好嘞", "好吧", "好啊", "好", "嗯嗯", "嗯", "是的", "是",
    "对的", "对", "可以可以", "可以的", "可以", "行的", "行吧", "行啊", "行", "确认", "确定", "同意", "允许",
    "批准", "批准了", "没问题", "当然可以", "当然", "继续", "执行", "去吧", "干吧", "就这么办", "就这样",
    "就这么定", "发吧", "发送", "提交", "yes", "yep", "yeah", "sure", "ok", "okay", "goahead", "goahead",
];

/// Words allowed next to an approval, but not an answer on their own.
const POLITE: &[&str] = &[
    "请", "请你", "谢谢", "谢谢你", "多谢", "吧", "呀", "啊", "呢", "了", "哦", "啦", "嘛", "麻烦你了",
    "辛苦了", "就行", "就可以", "就", "行吗", "好吗", "可以吗", "发送吧", "发吧",
];

fn consume_tokens<'a>(mut text: &'a str, tokens: &[&str]) -> Option<&'a str> {
    let mut hit = false;
    'outer: loop {
        for t in tokens {
            if let Some(rest) = text.strip_prefix(t) {
                if !rest.is_empty() || !hit {
                    text = rest;
                    hit = true;
                    if text.is_empty() {
                        break 'outer;
                    }
                    continue 'outer;
                }
            }
        }
        break;
    }
    hit.then_some(text)
}

/// The answer to a yes or no question. One refusal is enough, but an approval must contain
/// nothing else ("好的，但是等一下" is not a plain yes).
pub fn answer(raw: &str) -> Option<bool> {
    if !has_chinese(raw) {
        return None;
    }
    let clean = normalize(raw);
    if clean.is_empty() {
        return None;
    }
    let text = strip_affix(&clean, POLITE, true);
    let text = strip_affix(text, POLITE, false);
    if text.is_empty() {
        return None;
    }
    let probe = text
        .replace("不错", "")
        .replace("不客气", "")
        .replace("不用谢", "")
        .replace("不好意思", "")
        .replace("差不多", "");
    if REFUSALS.iter().any(|r| probe.starts_with(r) || probe.contains(r)) {
        return Some(false);
    }
    // Consume approval phrases from the front; anything left over means it is not a yes.
    let mut rest = text;
    let mut agreed = false;
    while !rest.is_empty() {
        let mut hit = false;
        for p in APPROVALS {
            if let Some(r) = rest.strip_prefix(p) {
                rest = r;
                agreed = true;
                hit = true;
                break;
            }
        }
        if !hit {
            break;
        }
        let stripped = strip_affix(rest, POLITE, true);
        rest = stripped;
    }
    (agreed && rest.is_empty()).then_some(true)
}

/// 确认框里的"不再询问 / 始终允许"类说法（等价于 Always allow，之后不再弹确认）。
/// 含拒绝词（不行 / 不要 / 不能 …）时返回 false，由 `answer` 判为拒绝。
pub fn is_bypass(raw: &str) -> bool {
    if !has_chinese(raw) {
        return false;
    }
    let clean = normalize(raw);
    const BYPASS: &[&str] = &[
        "不再询问", "别再问", "不要再问", "不用再问", "别问了", "以后别问", "以后不用问", "以后不再问",
        "始终允许", "总是允许", "一直允许", "永远允许", "始终同意", "总是同意", "全部允许", "都允许",
        "以后都允许", "绕过权限", "跳过确认", "跳过权限", "绕过确认", "免确认", "自动允许", "总是放行",
    ];
    if !BYPASS.iter().any(|p| clean.contains(p)) {
        return false;
    }
    const NO: &[&str] = &["不行", "不要", "不可以", "不能", "拒绝", "不允许", "千万别", "别这样", "否认", "不同意"];
    !NO.iter().any(|n| clean.contains(n))
}

/// Whether Chinese speech reads like a request or a correction (used to route live mic input).
pub fn looks_like_instruction(raw: &str) -> bool {
    if !has_chinese(raw) {
        return false;
    }
    let clean = normalize(raw);
    if clean.is_empty() {
        return false;
    }
    let text = strip_affix(&clean, FRONT_FILLERS, true);
    if interpret(raw).is_some() || is_unfinished(raw) {
        return true;
    }
    let lead_hit = LEADS.iter().any(|(zh, _)| text.starts_with(zh));
    if lead_hit {
        return true;
    }
    const VERBS: &[&str] = &[
        "打开", "关闭", "关掉", "点击", "点一下", "点开", "输入", "搜索", "查找", "滚动", "滑动", "切换", "回到",
        "返回", "启动", "运行", "新建", "创建", "画", "写", "删除", "删掉", "发送", "复制", "粘贴", "剪切",
        "保存", "放大", "缩小", "播放", "暂停", "停止", "取消", "继续", "调整", "设置", "选择", "勾选", "选",
        "拖", "移动", "填", "填写", "提交", "登录", "注册", "下载", "上传", "安装", "卸载", "打开网页", "刷新",
        "翻译", "总结", "整理", "修改", "改一下", "换", "加", "给", "帮", "把", "将", "调", "别", "不要", "先", "再",
        "重新", "试试", "看一下", "看看", "找一下", "关一下", "确认", "同意", "允许", "拒绝",
    ];
    // "把音量调大": starts with 把, contains a verb.
    if text.starts_with('把') || text.starts_with('将') {
        return VERBS.iter().any(|v| text.contains(v));
    }
    VERBS.iter().any(|v| text.starts_with(v))
}

/// Split a transcript into word-like tokens for steering: whitespace tokens, with every Han
/// character as its own token (Chinese has no spaces, so "打开计算器" is five steerable words).
/// Non-Chinese text tokenizes exactly like `split_whitespace`.
pub fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let mut cur = String::new();
        for ch in word.chars() {
            if is_han(ch) {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                out.push(ch.to_string());
            } else {
                cur.push(ch);
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
    }
    out
}

/// Join tokens back into text: no space between Han characters or Chinese punctuation,
/// a single space everywhere else (so English joins exactly like `join(" ")`).
pub fn join_tokens(tokens: &[String]) -> String {
    let mut out = String::new();
    for t in tokens {
        if !out.is_empty() {
            let prev = out.chars().last().unwrap_or(' ');
            let next = t.chars().next().unwrap_or(' ');
            let tight = is_han(prev) || is_han(next) || is_cjk_punct(prev) || is_cjk_punct(next);
            if !tight {
                out.push(' ');
            }
        }
        out.push_str(t);
    }
    out
}

/// Number of steerable words in `text` (Han characters count one each).
pub fn word_count(text: &str) -> usize {
    tokens(text).len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_known_apps_and_sites() {
        assert_eq!(command("打开计算器").as_deref(), Some("open calculator"));
        assert_eq!(command("请帮我打开记事本。").as_deref(), Some("open notepad"));
        assert_eq!(command("打开文件资源管理器").as_deref(), Some("open explorer"));
        assert_eq!(command("打开设置").as_deref(), Some("open settings"));
        assert_eq!(command("把终端打开").is_none(), true);
        assert_eq!(command("启动终端").as_deref(), Some("open terminal"));
        assert_eq!(command("打开画图软件").as_deref(), Some("open paint"));
        assert_eq!(command("打开微信").as_deref(), Some("open wechat"));
        assert_eq!(command("打开百度").as_deref(), Some("open baidu"));
        assert_eq!(command("打开哔哩哔哩").as_deref(), Some("open bilibili"));
        assert_eq!(command("上知乎").as_deref(), Some("open zhihu"));
        assert_eq!(command("去淘宝网").as_deref(), Some("open taobao"));
        assert_eq!(command("打开淘宝网站").as_deref(), Some("open taobao"));
        assert_eq!(command("打开下载文件夹").as_deref(), Some("open downloads"));
        assert_eq!(command("打开文档").as_deref(), Some("open documents"));
        assert_eq!(command("打开桌面").as_deref(), Some("open desktop"));
        assert_eq!(command("打开 qq 音乐").as_deref(), Some("open qq music"));
        assert_eq!(command("打开剪映").as_deref(), Some("open jianying"));
        assert_eq!(command("打开谷歌浏览器").as_deref(), Some("open chrome"));
    }

    #[test]
    fn switches_and_returns() {
        assert_eq!(command("回到百度").as_deref(), Some("go back to baidu"));
        assert_eq!(command("切回哔哩哔哩").as_deref(), Some("go back to bilibili"));
        assert_eq!(command("切换到知乎").as_deref(), Some("switch to zhihu"));
        assert_eq!(command("切到记事本").as_deref(), Some("switch to notepad"));
    }

    #[test]
    fn opens_urls_verbatim() {
        assert_eq!(
            command("打开 https://example.com/a?b=1。").as_deref(),
            Some("open https://example.com/a?b=1")
        );
        assert_eq!(command("访问 www.baidu.com").as_deref(), Some("open www.baidu.com"));
    }


    #[test]
    fn scrolls_with_direction_and_amount() {
        assert_eq!(command("向下滚动").as_deref(), Some("scroll down"));
        assert_eq!(command("往下滚").as_deref(), Some("scroll down"));
        assert_eq!(command("往下一点").as_deref(), Some("scroll down a bit"));
        assert_eq!(command("滚动一下").is_none(), true);
        assert_eq!(command("继续往下").as_deref(), Some("scroll down"));
        assert_eq!(command("下滚").as_deref(), Some("scroll down"));
        assert_eq!(command("向上滚动一下").as_deref(), Some("scroll up"));
        assert_eq!(command("往上一点").as_deref(), Some("scroll up a bit"));
        assert_eq!(command("滚到底部").as_deref(), Some("go to bottom"));
        assert_eq!(command("回到顶部").as_deref(), Some("go to top"));
        assert_eq!(command("向下翻一页").as_deref(), Some("page down"));
        assert_eq!(command("向左滚动").as_deref(), Some("scroll left"));
        assert_eq!(command("滚动这个页面到最下面").as_deref(), Some("go to bottom"));
    }

    #[test]
    fn hotkeys_and_common_phrases() {
        assert_eq!(command("撤销").as_deref(), Some("undo"));
        assert_eq!(command("刷新页面").as_deref(), Some("refresh page"));
        assert_eq!(command("关闭标签页").as_deref(), Some("close tab"));
        assert_eq!(command("新建标签页").as_deref(), Some("new tab"));
        assert_eq!(command("全选").as_deref(), Some("select all"));
        assert_eq!(command("复制").as_deref(), Some("copy"));
        assert_eq!(command("粘贴一下").as_deref(), Some("paste"));
        assert_eq!(command("保存").as_deref(), Some("save"));
        assert_eq!(command("放大一点").as_deref(), Some("zoom in"));
        assert_eq!(command("把音量调大").as_deref(), Some("volume up"));
        assert_eq!(command("大点声").as_deref(), Some("volume up"));
        assert_eq!(command("小声一点").is_none(), true);
        assert_eq!(command("下一首").as_deref(), Some("next track"));
        assert_eq!(command("最小化窗口").as_deref(), Some("minimize window"));
        assert_eq!(command("按回车").as_deref(), Some("press enter"));
        assert_eq!(command("返回").as_deref(), Some("go back"));
    }

    #[test]
    fn stops_waits_and_drops() {
        assert_eq!(command("停下").as_deref(), Some("stop"));
        assert_eq!(command("停止").as_deref(), Some("stop"));
        assert!(is_control("停下来"));
        assert!(is_control("等等"));
        assert!(is_control("算了"));
        assert!(!is_control("打开计算器"));
        assert_eq!(command("取消").as_deref(), Some("cancel"));
        assert_eq!(command("全部停止").as_deref(), Some("stop everything"));
        assert_eq!(command("继续").as_deref(), Some("continue"));
        assert_eq!(command("取消上一个任务").as_deref(), Some("cancel previous task"));
        assert_eq!(command("没事了").as_deref(), Some("never mind"));
    }

    #[test]
    fn leaves_multi_clause_requests_to_the_model() {
        assert_eq!(command("打开百度然后搜索天气").is_none(), true);
        assert_eq!(command("打开设置里的蓝牙").is_none(), true);
        assert_eq!(command("打开我昨天写的那个文档").is_none(), true);
        assert_eq!(command("帮我看看这个页面上写了什么").is_none(), true);
        assert_eq!(command("你吃饭了吗").is_none(), true);
    }

    #[test]
    fn leads_keep_the_rest_for_the_model() {
        assert_eq!(lead("把它改成红色").as_deref(), Some("make it 红色"));
        assert_eq!(lead("不对，是第二个").as_deref(), Some("no, 是第二个"));
        assert_eq!(lead("然后打开计算器").as_deref(), Some("and then open calculator"));
        assert_eq!(lead("用蓝色").as_deref(), Some("use 蓝色"));
        assert_eq!(lead("顺便也加上标题").as_deref(), Some("also 也加上标题"));
        assert_eq!(lead("用红色").as_deref(), Some("use 红色"));
        assert_eq!(lead("其实用谷歌浏览器").as_deref(), Some("actually 用谷歌浏览器"));
        assert_eq!(lead("打开计算器").is_none(), true);
    }

    #[test]
    fn answers_yes_and_no() {
        assert_eq!(answer("好的"), Some(true));
        assert_eq!(answer("可以，发送吧"), Some(true));
        assert_eq!(answer("确认"), Some(true));
        assert_eq!(answer("没问题"), Some(true));
        assert_eq!(answer("是的，谢谢"), Some(true));
        assert_eq!(answer("不要"), Some(false));
        assert_eq!(answer("不行"), Some(false));
        assert_eq!(answer("取消"), Some(false));
        assert_eq!(answer("好的，但是等一下"), Some(false));
        assert_eq!(answer("今天天气不错"), None);
        assert_eq!(answer("hello"), None);
    }

    #[test]
    fn thanks_and_destructive() {
        assert!(is_thanks("谢谢"));
        assert!(is_thanks("太棒了"));
        assert!(is_thanks("好的，谢谢！"));
        assert!(!is_thanks("打开计算器"));
        assert!(is_destructive("帮我删除桌面上的文件"));
        assert!(is_destructive("清空回收站"));
        assert!(!is_destructive("打开计算器"));
    }

    #[test]
    fn labels_on_chinese_windows() {
        assert!(is_consequential_label("发送"));
        assert!(is_consequential_label("发送(S)"));
        assert!(is_consequential_label("立即购买"));
        assert!(is_consequential_label("删除"));
        assert!(is_consequential_label("确认支付"));
        assert!(!is_consequential_label("取消"));
        assert!(!is_consequential_label("保存"));
        assert!(!is_consequential_label("置于底层"));
        assert!(is_message_field("说点什么..."));
        assert!(is_message_field("写评论"));
        assert!(!is_message_field("搜索"));
        assert!(is_search_field("搜索"));
        assert!(is_search_field("搜索或输入网址"));
    }

    #[test]
    fn unfinished_and_bare_verbs() {
        assert!(is_unfinished("帮我打开"));
        assert!(is_unfinished("我想删除"));
        assert!(!is_unfinished("打开计算器"));
        assert!(is_bare_verb("打开"));
        assert!(is_filler("嗯"));
        assert!(!is_filler("计算器"));
    }

    #[test]
    fn tokens_split_han_characters_and_join_back() {
        let t = tokens("打开计算器");
        assert_eq!(t.len(), 5);
        assert_eq!(join_tokens(&t), "打开计算器");
        let mixed = tokens("打开 Chrome 浏览器");
        assert_eq!(join_tokens(&mixed), "打开Chrome浏览器");
        assert_eq!(tokens("open calculator"), vec!["open", "calculator"]);
        assert_eq!(word_count("打开计算器"), 5);
    }

    #[test]
    fn instructions_route_live_microphone_input() {
        assert!(looks_like_instruction("打开计算器"));
        assert!(looks_like_instruction("把音量调大"));
        assert!(looks_like_instruction("然后搜索天气"));
        assert!(looks_like_instruction("不对，是第二个"));
        assert!(!looks_like_instruction("今天天气真不错"));
    }
    /// 本机 Qwen3-ASR（zh_CN-huayan-medium 合成语音回放）实测输出的回归：
    /// 流式中间结果不得被判成完整的本地命令，最终结果里正确的指令仍要认出。
    #[test]
    fn real_asr_partials_never_become_local_commands() {
        for garbage in ["打开至", "能把标", "能把标题改", "黑碟打", "黑碟打开", "他说打开卫", "打开机", "是本"] {
            assert_eq!(command(garbage), None, "partial {:?} must not dispatch a local command", garbage);
        }
        assert_eq!(command("请帮我打开计算器。").as_deref(), Some("open calculator"));
        // 同音误识纠偏：“打开卫星”被听成“打开卫星”，仍能打开微信。
        assert_eq!(command("打开卫星。").as_deref(), Some("open wechat"));
        // 旁话（“他说……但我现在不想用”）不能被当成指令直接执行。
        assert_eq!(command("他说打开微信，但我现在不想用。"), None);
    }
}
