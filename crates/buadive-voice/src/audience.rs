//! Route continuous microphone input before it can steer a task or trigger a local action.
//! While a task is running, both partial and final transcripts need evidence of
//! a request. Unrelated speech must never reach the interruption queue.
fn words(raw: &str) -> String {
    raw.split(|c: char| !c.is_alphanumeric() && !matches!(c, '\'' | '’'))
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
        .replace('’', "'")
}

use buadive_core::chinese;

/// 中文：唤醒词（“dive”“skydive”“bua dive”，前面可带“嘿 / 嗨 / 你好”）之后剩下的请求。
fn zh_addressed_tail(raw: &str) -> Option<String> {
    let mut rest = chinese::normalize(raw);
    const GREET: &[&str] = &["嘿", "嗨", "你好", "喂", "哎", "那个", "嗯嗯", "嗯", "好的"];
    loop {
        let before = rest.clone();
        for g in GREET {
            if let Some(t) = rest.strip_prefix(g) {
                if !t.is_empty() {
                    rest = t.to_string();
                    break;
                }
            }
        }
        if rest == before {
            break;
        }
    }
    // "黑碟 / 黑叠" 是 Qwen3-ASR 对英文唤醒词 "Dive" 的常见同音误识。
    for name in ["skydive", "buadive", "dive", "小dive", "黑碟", "黑叠", "黑谍"] {
        if let Some(tail) = rest.strip_prefix(name) {
            if !tail.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                return Some(tail.to_string());
            }
        }
    }
    None
}

fn zh_addressed(raw: &str) -> bool {
    zh_addressed_tail(raw).is_some()
}

/// 中文是否像一条指令或纠正（复用了 chinese 模块的动词表与本地匹配）。
fn zh_instruction(raw: &str) -> bool {
    chinese::looks_like_instruction(raw) || chinese::command(raw).is_some()
}

/// 说给别人听的话、转述、寒暄——不能打断任务。
fn zh_side_conversation(raw: &str) -> bool {
    if zh_addressed(raw) {
        return false;
    }
    let clean = chinese::normalize(raw);
    const SIDE: &[&str] = &[
        "他说", "她说", "他们说", "他告诉我", "我告诉他", "我告诉她", "我妈说", "我爸说", "我朋友说",
        "你吃了吗", "你吃饭了吗", "你好吗", "最近怎么样", "明天见", "回头聊", "晚上吃什么", "帮我跟他说",
        "跟他说", "跟她说", "你猜", "讲个笑话", "你觉得呢", "周末去哪",
    ];
    SIDE.iter().any(|s| clean.starts_with(s) || clean.contains(s))
}

fn zh_follow_up(raw: &str) -> bool {
    if !zh_instruction(raw) {
        return false;
    }
    let clean = chinese::normalize(raw);
    const PREFIX: &[&str] = &[
        "其实", "不是", "不对", "我是说", "我说的是", "改成", "换成", "再加", "加个", "加上", "另外", "然后",
        "接着", "但是", "不过", "还要", "不用", "别用", "把它", "把这个", "重新", "顺便", "再",
    ];
    PREFIX.iter().any(|p| clean.starts_with(p))
}

/// 空闲时只有固定目的地（“打开 YouTube”）可以先发第一步。
fn zh_site_head(clean: &str) -> Option<&str> {
    for head in ["打开youtube", "打开github", "打开bilibili", "打开哔哩哔哩"] {
        if let Some(rest) = clean.strip_prefix(head) {
            let tail = rest.strip_prefix("然后").or_else(|| rest.strip_prefix("接着")).or_else(|| rest.strip_prefix("再"))?;
            if ["搜索", "搜一下", "搜", "查找", "找", "看", "播放"].iter().any(|v| tail.starts_with(v)) {
                return Some(head);
            }
        }
    }
    None
}

fn zh_can_steer_early(raw: &str, active: bool) -> bool {
    if let Some(tail) = zh_addressed_tail(raw) {
        return chinese::word_count(&tail) >= 2;
    }
    let clean = chinese::normalize(raw);
    let eligible = if active { zh_instruction(raw) } else { zh_site_head(&clean).is_some() };
    eligible && !zh_side_conversation(raw)
}

pub fn addressed(raw: &str) -> bool {
    if chinese::has_chinese(raw) {
        return zh_addressed(raw);
    }
    payload(&words(raw)).is_some()
}

pub fn follow_up(raw: &str) -> bool {
    if chinese::has_chinese(raw) {
        return zh_follow_up(raw);
    }
    let line = words(raw);
    if !instruction(&line) {
        return false;
    }
    [
        "actually ",
        "i meant ",
        "i mean ",
        "i said ",
        "no ",
        "wait ",
        "rather ",
        "instead ",
        "also ",
        "then ",
        "and ",
        "but ",
        "with ",
        "plus ",
        "except ",
        "one more thing ",
        "make it ",
        "make that ",
        "change it ",
        "use ",
        "add ",
        "nej ",
        "jeg mente ",
        "jeg sagde ",
        "i stedet ",
        "og ",
        "også ",
        "med ",
        "brug ",
        "tilføj ",
        "gør den ",
        "gør det ",
    ]
    .iter()
    .any(|prefix| line.starts_with(prefix))
}

pub fn can_steer_early(raw: &str, active: bool) -> bool {
    if chinese::has_chinese(raw) {
        return zh_can_steer_early(raw, active);
    }
    let line = words(raw);
    if let Some(request) = payload(&line) {
        return request.split_whitespace().count() >= 2;
    }
    let eligible = if active { instruction(&line) } else { site_clause(&line).is_some() };
    eligible && !side_conversation(raw)
}

// Display an intended request even when its destination is incomplete or
// the action must wait for final speech. Never display a bystander's aside.
pub(crate) fn show_partial(raw: &str, active: bool, user_activated: bool) -> bool {
    addressed(raw)
        || ((active || user_activated)
            && (instruction(&words(raw)) || zh_instruction(raw))
            && !side_conversation(raw))
}

/// Check the final text independently. A rejected partial can otherwise
/// interrupt a task as soon as the recognizer finishes the same sentence.
pub(crate) fn accept_final(raw: &str, active: bool) -> bool {
    if !active {
        return !side_conversation(raw);
    }
    if addressed(raw) || buadive_core::app_command::parse(raw).is_some()
        || buadive_core::to_english(raw).is_some()
    {
        return true;
    }
    if chinese::has_chinese(raw) {
        return !zh_side_conversation(raw) && zh_instruction(raw);
    }
    !side_conversation(raw) && instruction(&words(raw))
}

fn instruction(mut line: &str) -> bool {
    // A connective only joins clauses. "And he tried..." needs to stay
    // silent, whereas "and then open the browser" has its own instruction.
    while let Some(rest) = [
        "uh ", "um ", "hey ", "ok ", "okay ", "now ", "please ", "just ",
        "and ", "also ", "then ", "but ", "one more thing ", "go ahead and ",
        "can you ", "could you ", "would you ", "will you ", "i want you to ",
        "i need you to ", "i'd like you to ", "i would like you to ",
        "hej ", "og ", "også ", "så ", "men ", "kan du ", "vil du ", "kunne du ",
        "lige ", "venligst ", "jeg vil gerne have dig til at ",
    ].iter().find_map(|prefix| line.strip_prefix(prefix)) {
        line = rest;
    }
    if imperative(line) || matches!(line, "pause" | "resume" | "continue" | "keep going"
        | "go ahead" | "undo" | "redo" | "try again" | "start over" | "skip" | "go back"
        | "faster" | "slower" | "fortsæt" | "fortryd" | "prøv igen" | "start forfra"
        | "hurtigere" | "langsommere" | "gå tilbage" | "vent" | "hold on")
    {
        return true;
    }
    if [
        "start ", "play ", "give it ", "give me ", "include ", "put ", "keep ", "pause ", "resume ", "continue ", "switch back ", "focus ",
        "navigate ", "return to ", "select ", "choose ", "enter ", "write ", "create ",
        "save ", "copy ", "paste ", "delete ", "remove ", "send ", "edit ", "read ",
        "look up ", "tell me ", "help me ", "summarize ", "explain ", "check ", "set ",
        "turn ", "run ", "use ", "add ", "make ", "change ", "replace ", "undo ",
        "skip ", "don't ", "do not ", "why did you ", "what are you doing",
        "åbn ", "åbne ", "luk ", "lukke ", "skift ", "skifte ", "gå til ", "flyt ",
        "flytte ", "tryk ", "trykke ", "klik ", "klikke ", "rul ", "søg ", "søge ",
        "vis ", "vise ", "skriv ", "skrive ", "vælg ", "brug ", "bruge ", "gør ",
        "gøre ", "lav ", "lave ", "tilføj ", "tilføje ", "ændr ", "ændre ", "spil ",
        "afspil ", "sæt ", "slet ", "gem ", "fortsæt ", "hvad laver du",
    ].iter().any(|prefix| line.starts_with(prefix)) {
        return true;
    }

    // An explicitly marked correction or constraint can have a bare noun,
    // number or color as its entire payload. Exclude reports and reactions.
    let Some(rest) = [
        "actually ", "i meant ", "i mean ", "i said ", "no ", "wait ", "rather ",
        "instead ", "with ", "plus ", "except ", "not the ", "nej ", "vent ",
        "jeg mente ", "jeg sagde ", "i stedet ", "med ", "uden ", "det skal være ",
    ].iter().find_map(|prefix| line.strip_prefix(prefix)) else {
        return false;
    };
    let rest = ["i meant ", "i said ", "i mean ", "jeg mente ", "jeg sagde "]
        .iter().find_map(|prefix| rest.strip_prefix(prefix)).unwrap_or(rest);
    let first = rest.split_whitespace().next().unwrap_or("");
    !matches!(first, "" | "he" | "she" | "they" | "we" | "i" | "him" | "her" | "them"
        | "it's" | "that's" | "it" | "what" | "why" | "how" | "han" | "hun" | "de"
        | "vi" | "jeg" | "ham" | "hende" | "hvad" | "hvorfor" | "hvordan")
        && !matches!(rest, "the" | "a" | "an" | "uh" | "um" | "den" | "det" | "en" | "et")
        && !["this is ", "that is ", "det er ", "den er "].iter().any(|p| rest.starts_with(p))
}

fn imperative(line: &str) -> bool {
    [
        "open ", "launch ", "switch ", "go to ", "search ", "find ", "show ", "close ", "click ",
        "scroll ", "move ", "resize ", "draw ", "type ", "press ",
    ]
    .iter()
    .any(|prefix| line.starts_with(prefix))
}

/// A clear imperative can stream the first planned action. Ambiguous speech
/// waits for the full audience decision, even during a conversation.
pub fn direct_request(raw: &str) -> bool {
    (imperative(&words(raw)) || zh_instruction(raw)) && !side_conversation(raw)
}

// Two-word, fixed destinations only. In particular, "Open YouTube" alone
// may still become "Open YouTube Music". Never stream the search terms.
fn site_clause(line: &str) -> Option<&str> {
    let (head, rest) = line.split_once(" and").or_else(|| line.split_once(" then"))?;
    if !matches!(head, "open youtube" | "launch youtube" | "open github" | "launch github") {
        return None;
    }
    if rest.is_empty() {
        return Some(head);
    }
    let tail = rest.strip_prefix(' ')?;
    let tail = tail.strip_prefix("then ").unwrap_or(tail);
    matches!(tail.split_whitespace().next(), Some("search" | "find" | "show")).then_some(head)
}

/// Require agreement across distinct recognizer updates and an explicit
/// clause break. Only the first clause may be dispatched before finalization.
pub(crate) fn navigation_head(previous: &str, current: &str, user_activated: bool) -> Option<String> {
    if current.contains(['-', '+']) || previous.contains(['-', '+']) {
        return None; // Never normalize a relative workspace number to an absolute one.
    }
    let line = words(current);
    let before = words(previous);
    if let Some(head) = site_clause(&line) {
        return (user_activated && can_steer_early(current, false) && direct_request(previous) && before != line
            && (before == head || site_clause(&before) == Some(head)))
            .then(|| head.to_string());
    }
    let (head, next) = line.split_once(" and ").or_else(|| line.split_once(" then "))?;
    let next = next.strip_prefix("then ").unwrap_or(next);
    if !imperative(next) || !direct_request(current)
        || !["switch to workspace ", "go to workspace "].iter().any(|p| head.starts_with(p))
    {
        return None;
    }
    let old_tail = before.strip_prefix(head)?;
    if !matches!(old_tail.split_whitespace().next(), None | Some("and" | "then")) {
        return None;
    }
    Some(head.to_string())
}

fn payload(clean: &str) -> Option<&str> {
    let mut rest = clean;
    while let Some(tail) = ["uh ", "um ", "hey ", "ok ", "okay ", "hi ", "hello ", "yo ", "hej "]
        .iter()
        .find_map(|prefix| rest.strip_prefix(prefix))
    {
        rest = tail;
    }
    ["skydive", "sky dive", "bua dive", "buadive", "dive"]
        .iter()
        .find_map(|name| {
            let tail = rest.strip_prefix(name)?;
            if tail.is_empty() {
                Some("")
            } else {
                tail.strip_prefix(' ')
            }
        })
}

pub fn side_conversation(raw: &str) -> bool {
    if addressed(raw) {
        return false;
    }
    if chinese::has_chinese(raw) {
        return zh_side_conversation(raw);
    }
    let text = words(raw);
    let mut line = text.as_str();
    while let Some(tail) = [
        "uh ",
        "um ",
        "yeah ",
        "well ",
        "so ",
        "like ",
        "and ",
        "but ",
        "then ",
        "actually ",
        "also ",
        "no ",
        "wait ",
        "okay ",
        "ok ",
        "og ",
        "så ",
        "men ",
        "nej ",
        "også ",
    ]
    .iter()
    .find_map(|prefix| line.strip_prefix(prefix))
    {
        line = tail;
    }
    // A report, quotation, or a request directed at another person can
    // contain a perfectly valid desktop command.
    let starts = |prefix: &str| {
        line == prefix
            || line
                .strip_prefix(prefix)
                .is_some_and(|s| s.starts_with(' '))
    };
    if [
        "i was saying",
        "i told",
        "he said",
        "she said",
        "they said",
        "he told",
        "she told",
        "they told",
        "he",
        "she",
        "they",
        "han",
        "hun",
        "de sagde",
        "jeg fortalte",
        "we were",
        "i'm talking to",
        "i am talking to",
        "are you coming",
        "how was your",
        "how are you doing",
        "what are you doing tonight",
        "see you",
        "i'll call",
        "call you back",
        "nice to meet you",
        "talk to you",
        "pass me",
        "can you pass me",
        "can you hear me on the call",
        "mom",
        "mum",
        "dad",
        "honey",
        "babe",
        "bro",
        "dude",
    ]
    .iter()
    .any(|s| starts(s))
    {
        return true;
    }
    if follow_up(raw) {
        return false;
    }
    // Do not mistake a noun in dictated text or a search string for an addressee.
    let Some((first, rest)) = line.split_once(' ') else {
        return false;
    };
    let other = if matches!(first, "hey" | "hi" | "hello") {
        rest
    } else if raw.split_once(',').is_some_and(|(s, _)| words(s) == first)
        && !matches!(
            first,
            "okay"
                | "ok"
                | "please"
                | "actually"
                | "now"
                | "wait"
                | "no"
                | "yes"
                | "then"
                | "next"
                | "first"
                | "instead"
                | "sure"
                | "nej"
                | "vent"
                | "og"
                | "også"
                | "med"
        )
    {
        line
    } else {
        return false;
    };
    let name = other.split_whitespace().next().unwrap_or("");
    !matches!(
        name,
        "can"
            | "could"
            | "would"
            | "will"
            | "please"
            | "what"
            | "how"
            | "why"
            | "where"
            | "when"
            | "who"
            | "is"
            | "do"
            | "show"
            | "open"
            | "go"
            | "find"
            | "play"
            | "switch"
            | "close"
            | "start"
            | "stop"
            | "click"
            | "type"
            | "search"
            | "move"
            | "resize"
            | "launch"
            | "tell"
            | "help"
            | "set"
            | "turn"
            | "write"
            | "read"
            | "explain"
            | "take"
            | "scroll"
            | "kan"
            | "vil"
            | "kunne"
            | "åbn"
            | "skift"
            | "flyt"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_requests_are_routed_like_english() {
        assert!(addressed("嘿 Dive，打开计算器"));
        assert!(addressed("dive 帮我搜索今天的新闻"));
        assert!(!addressed("打开计算器"));
        assert!(can_steer_early("dive 打开百度", true));
        assert!(can_steer_early("打开计算器", true));
        assert!(can_steer_early("打开 YouTube 然后搜索猫", false));
        assert!(!can_steer_early("打开 YouTube", false));
        assert!(!can_steer_early("他说打开优酷看视频", true));
        assert!(show_partial("请帮我打开记事本", true, false));
        assert!(!show_partial("他说打开记事本", true, true));
        assert!(accept_final("把标题改成红色", true));
        assert!(!accept_final("你吃饭了吗", true));
        assert!(direct_request("打开计算器"));
        assert!(!direct_request("明天见"));
        assert!(side_conversation("他说打开计算器"));
        assert!(!side_conversation("dive 打开计算器"));
        assert!(follow_up("把它改成蓝色，其实"));
        assert!(!follow_up("打开计算器"));
    }

    #[test]
    fn idle_sites_require_distinct_matching_updates_and_a_boundary() {
        let boundary = "Open YouTube and";
        let full = "Open YouTube and search for cats";
        for active in [false, true] {
            assert!(can_steer_early(boundary, active));
            assert!(can_steer_early(full, active));
            assert!(!can_steer_early("I told him to open YouTube", active));
            assert!(!show_partial("Hey Sam, open YouTube", active, true));
        }
        assert_eq!(navigation_head(boundary, full, true).as_deref(), Some("open youtube"));
        assert_eq!(navigation_head("Launch GitHub", "Launch GitHub then find a project", true)
            .as_deref(), Some("launch github"));
        for prev in ["", "Open GitHub", "Open YouTube Music", boundary, "I told him to open YouTube"] {
            assert!(navigation_head(prev, boundary, true).is_none(), "{prev}");
        }
        for text in ["Open YouTube", "Open YouTube Studio and", "Open YouTube and actually no",
            "Open YouTube and then delete a video", "Open Docs and", "Open YouTube and send it",
            "Buy a subscription and", "Open a link and", "Open YouTube or GitHub"]
        {
            assert!(!can_steer_early(text, false), "{text}");
            assert!(navigation_head("Open YouTube", text, true).is_none(), "{text}");
        }
    }

    #[test]
    fn early_navigation_needs_stability_and_a_real_next_clause() {
        let prior = "Go to workspace two.";
        let next = "Go to workspace two and open Firefox";
        assert_eq!(navigation_head(prior, next, false).as_deref(), Some("go to workspace two"));
        assert!(navigation_head("Go to workspace three", next, true).is_none());
        assert!(navigation_head("Go to workspace twenty", next, true).is_none());
        assert!(navigation_head("Go to workspace -2", "Go to workspace -2 and open mail", true).is_none());
        for text in ["Go to workspace two", "Go to workspace two and", "Go to workspace two or four",
            "Go to workspace two and actually no", "I told him to go to workspace two and open mail",
            "Switch to next workspace and open mail", "Move this window to workspace two and open mail"]
        {
            assert!(navigation_head(prior, text, true).is_none(), "{text}");
        }
    }

    #[test]
    fn reactions_and_fragments_do_not_preempt_active_work() {
        for text in [
            "The Orden", "the other thing", "on the", "what the fuck is it doing?",
            "Hvad fanden laver den?", "hvorfor gør den det", "det ser sjovt ud",
            "And he tried to open a terminal", "and he", "and then she asked me",
            "And I think that looks better", "Also, the other guy agreed", "Og hun åbnede den",
            "Actually this is funny", "No, I don't think so", "With him", "and then please",
            "Can you believe it?", "Please pass me the salt", "Can you grab my bag?",
        ] {
            assert!(!can_steer_early(text, true), "partial: {text}");
            assert!(!accept_final(text, true), "final: {text}");
            assert!(!follow_up(text), "follow-up: {text}");
        }
        assert!(accept_final("What is that on the screen?", false));
    }

    #[test]
    fn keep_natural_corrections_commands_and_explicit_addresses() {
        for text in [
            "Okay, I want you to go to workspace two", "Can you please move it to the left?",
            "Actually make it green", "No, I meant three", "And then open a terminal",
            "Also, add a title", "With two rows", "Keep going", "Nej, jeg mente tre",
            "Jeg sagde blå", "Og tilføj en overskrift", "Kan du lige åbne Firefox?",
            "Skift til skrivebord to", "Hej Skydive, hvad sker der?", "Hey Skydive, what's that?",
        ] {
            assert!(can_steer_early(text, true), "partial: {text}");
            assert!(accept_final(text, true), "final: {text}");
        }
        for text in ["Открой браузер", "افتح المتصفح", "Tunggu sebentar", "Hide the notch", "Fortsæt"] {
            assert!(accept_final(text, true), "{text}");
        }
    }

    #[test]
    fn speech_routing() {
        for s in [
            "Hey Sam, open the window",
            "I told him to click send",
            "And I told him to open mail",
            "No, Mom, can you pass me the salt?",
            "Actually, he said close it",
            "Sarah, could you open Firefox?",
            "Yeah, she said close it",
            "Can you pass me the salt?",
            "Dad, look at that",
        ] {
            assert!(side_conversation(s), "{s}");
            assert!(!can_steer_early(s, true), "{s}");
        }
        for s in [
            "Can you open Firefox?",
            "Open a terminal",
            "Hey, what time is it?",
            "Type 'hey Sam, please call'",
            "Hey Skydive",
            "Okay, close it",
            "Switch to workspace three",
            "Hey BUA Dive, help",
            "Search for she said",
            "Go back",
        ] {
            assert!(!side_conversation(s), "{s}");
        }
        for text in [
            "Actually, make it blue",
            "I said red",
            "Also, open mail",
            "and add a header",
            "Also, give it a roof",
            "No, the second one",
            "With, uh, two tabs",
            "Open the first link",
        ] {
            assert!(can_steer_early(text, true), "{text}");
        }
        assert!(!can_steer_early("I told him to open mail", true));
        assert!(direct_request("Draw me a two-story house."));
        assert!(!direct_request("Could you grab my bag?"));
        assert!(!direct_request("I told him to scroll down."));
        assert!(addressed("Uh, hey Sky Dive!"));
        assert!(!addressed("We talked about Skydive"));
        assert!(!can_steer_early("Okay, Skydive. Star.", true));
        assert!(!can_steer_early("Hey Sky Dive, stop", true));
        assert!(!can_steer_early("Open the first link", false));
        assert!(can_steer_early("Hey Skydive, open Firefox", false));
    }

    #[test]
    fn zh_asr_misheard_wake_word_still_addresses_dive() {
        assert!(addressed("黑碟打开计算器"));
        assert!(!addressed("黑碟"));
        let tail = zh_addressed_tail("黑碟打开记事本").unwrap();
        assert_eq!(chinese::command(&tail).as_deref(), Some("open notepad"));
    }
}
