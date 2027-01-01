//! What a notification says and shows, taken from its original text (XML).

/// The words in it, one entry for each piece of text that is not empty. `values` are the names and words
/// that Windows keeps beside the text, for the places where it only says `{name}`.
pub fn lines(xml: &str, values: &[(String, String)]) -> Vec<String> {
    texts(xml, values).into_iter().filter(|(_, source)| !source).map(|(t, _)| t).collect()
}
/// Where it comes from, if it says so apart from the message. Browsers put the address of the website there.
pub fn source(xml: &str, values: &[(String, String)]) -> Option<String> {
    let (t, _) = texts(xml, values).into_iter().find(|(_, source)| *source)?;
    Some(t.strip_prefix("www.").unwrap_or(&t).to_string())
}
/// Each piece of text, and whether it is the source.
fn texts(xml: &str, values: &[(String, String)]) -> Vec<(String, bool)> {
    let mut out = vec![];
    // Buttons and fields come after the visible part.
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        // Comments, processing instructions and CDATA outside a text element
        // are not elements, even if they contain something that looks like one.
        if let Some((body, end)) = [("!--", "-->"), ("?", "?>"), ("![CDATA[", "]]>")].iter().find_map(|(start, end)| Some((rest.strip_prefix(start)?, end))) {
            let Some((_, tail)) = body.split_once(end) else { break };
            rest = tail;
            continue;
        }
        if rest.starts_with("/visual") {
            break;
        }
        let Some(tag) = rest.strip_prefix("text") else { continue };
        rest = tag;
        let Some(end) = end_of_tag(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        if tag.ends_with('/') || !tag.is_empty() && !tag.starts_with(char::is_whitespace) {
            continue;
        }
        let Some((text, tail)) = text_content(after) else { break };
        rest = tail;
        let words = value(text.trim(), values).unwrap_or(text.trim());
        if !words.is_empty() {
            // However a file ends its lines, XML has only one way.
            let source = attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("attribution"));
            out.push((words.replace("\r\n", "\n"), source));
        }
    }
    out
}
/// What a piece of text says, and what follows it. In CDATA everything is meant as it stands, also what looks like a tag.
fn text_content(mut s: &str) -> Option<(String, &str)> {
    let mut out = String::new();
    loop {
        let (words, tag) = s.split_once('<')?;
        out.push_str(&plain(words));
        if let Some(tail) = tag.strip_prefix("/text") {
            return Some((out, tail));
        }
        s = if let Some(comment) = tag.strip_prefix("!--") {
            comment.split_once("-->")?.1
        } else if let Some(literal) = tag.strip_prefix("![CDATA[") {
            let (literal, tail) = literal.split_once("]]>")?;
            out.push_str(literal);
            tail
        } else {
            &tag[end_of_tag(tag)? + 1..]
        };
    }
}
/// What `{name}` stands for. A name without a value is no name, but something in braces.
fn value<'a>(words: &str, values: &'a [(String, String)]) -> Option<&'a str> {
    let name = words.strip_prefix('{')?.strip_suffix('}')?;
    values.iter().find(|(k, _)| k == name).map(|(_, v)| v.trim())
}
/// A `>` inside of quotes does not end a tag.
fn end_of_tag(s: &str) -> Option<usize> {
    let mut quote = None;
    s.char_indices().find_map(|(i, c)| {
        match (quote, c) {
            (None, '>') => return Some(i),
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
        None
    })
}

/// A picture shown beside the words, usually whoever wrote them.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: String,
    pub round: bool,
}

/// The picture that stands in for the app's icon, if it is a file on this PC.
pub fn face(xml: &str) -> Option<Face> {
    let mut rest = xml;
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let tag = &rest[..end_of_tag(rest)?];
        if attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            let path = file(&attr(tag, "src")?)?;
            return Some(Face { path, round: attr(tag, "hint-crop").is_some_and(|c| c.eq_ignore_ascii_case("circle")) });
        }
    }
    None
}

/// The large picture that comes with it, if it is a file on this PC: a photo somebody sent, or a screenshot.
pub fn picture(xml: &str) -> Option<String> {
    let mut rest = xml;
    while let Some(i) = rest.find("<image") {
        rest = &rest[i + 6..];
        let tag = &rest[..end_of_tag(rest)?];
        if !attr(tag, "placement").is_some_and(|p| p.eq_ignore_ascii_case("appLogoOverride")) {
            if let Some(path) = attr(tag, "src").and_then(|s| file(&s)) {
                return Some(path);
            }
        }
    }
    None
}

/// Whether it waits for an answer, as a call, an alarm and a reminder do. That takes its buttons.
pub fn asks(xml: &str) -> bool {
    head(xml).and_then(|t| attr(t, "scenario")).is_some_and(|s| ["alarm", "reminder", "incomingCall"].iter().any(|a| s.eq_ignore_ascii_case(a)))
}
/// What the first tag says about all of it.
fn head(xml: &str) -> Option<&str> {
    let rest = &xml[xml.find("<toast")? + 6..];
    Some(&rest[..end_of_tag(rest)?]).filter(|t| t.starts_with(char::is_whitespace))
}

/// What a click on a notification does.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    /// It opens an address.
    Open(String),
    /// The program that sent it gets these words back, and only that one knows what they mean.
    Tell(String),
    /// It says nothing about clicks, but has this name, by which its program may know it.
    Named(String),
}
/// What a click on it does, if it says so.
pub fn click(xml: &str) -> Option<Click> {
    let tag = head(xml)?;
    let words = attr(tag, "launch").filter(|w| !w.is_empty())?;
    match attr(tag, "activationType").unwrap_or_default().to_ascii_lowercase().as_str() {
        "protocol" => is_link(&words).then_some(Click::Open(words)),
        "" | "foreground" | "background" => Some(Click::Tell(words)),
        _ => None,
    }
}
/// What a click on one with this name does. Programs made with Electron rarely write anything about clicks into a
/// notification: they remember which one leads where.
pub fn click_named(xml: &str, tag: &str) -> Option<Click> {
    // Mostly the first tag says nothing at all.
    let elsewhere = head(xml).is_some_and(|t| attr(t, "activationType").is_some());
    click(xml).or_else(|| (xml.contains("<toast") && !elsewhere && tag_words(tag).is_some()).then(|| Click::Named(tag.into())))
}
/// How a program made with Electron is told that the notification of this name was clicked. It takes the words apart at
/// these signs, so a name with one of them would not arrive whole.
pub fn tag_words(tag: &str) -> Option<String> {
    (!tag.is_empty() && !tag.contains(['&', '='])).then(|| format!("type=click&tag={tag}"))
}
/// The class that an app of a package names for such words, in the manifest of the package.
pub fn listener(manifest: &str, app: &str) -> Option<String> {
    let of = |s: &str, name| attr(&s[..end_of_tag(s)?], name);
    let own = manifest.split("<Application").skip(1).find(|a| of(a, "Id").is_some_and(|id| id == app))?;
    of(&own[own.find("ToastNotificationActivation")?..], "ToastActivatorCLSID")
}
/// An address for a sender that says it only in the group of its notifications: the desktop app of Claude keeps
/// those of one session together, and has an address for every session.
pub fn session(aumid: &str, group: &str) -> Option<String> {
    let id = group.strip_prefix("session-").filter(|_| aumid.starts_with("Claude_"))?;
    let rest = id.strip_prefix("local_")?;
    let fine = (1..=64).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    fine.then(|| format!("claude://code/continue?session={id}"))
}
/// `ms-settings:…` or `https://…`, but no file and nothing that starts a program by its path. A notification has no reason
/// either to look through folders of another computer, or to start a troubleshooter that runs what it is told.
fn is_link(s: &str) -> bool {
    let Some((scheme, _)) = s.split_once(':') else { return false };
    // One letter is a drive.
    let named = scheme.len() > 1 && scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    named && !["file", "shell", "search", "search-ms", "ms-msdt"].iter().any(|n| scheme.eq_ignore_ascii_case(n))
}

/// Those of one sender together, as places in the list, which has the newest first. Whoever sent something last comes first.
pub fn groups<K: PartialEq>(from: &[K]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    for (i, k) in from.iter().enumerate() {
        match out.iter_mut().find(|g| from[g[0]] == *k) {
            Some(g) => g.push(i),
            None => out.push(vec![i]),
        }
    }
    out
}

/// Who sent all these: the one with the most first, and three at the most.
pub fn callers(from: &[&str]) -> String {
    let mut all = groups(from);
    all.sort_by_key(|g| std::cmp::Reverse(g.len()));
    let name = |g: &Vec<usize>| if g.len() > 1 { format!("{} {}", from[g[0]], g.len()) } else { from[g[0]].to_string() };
    all.iter().take(3).map(name).collect::<Vec<_>>().join(" · ")
}

/// What to write on the badge of an app: its number, or nothing for a sign that only wants to be noticed. `None`: no badge.
pub fn badge(xml: &str) -> Option<String> {
    let rest = &xml[xml.find("<badge")? + 6..];
    let v = attr(&rest[..end_of_tag(rest)?], "value")?;
    match v.trim().parse::<u32>() {
        Ok(0) => None,
        Ok(n) if n > 99 => Some("99+".into()),
        Ok(n) => Some(n.to_string()),
        // The others tell how the app is doing, such as `available` or `playing`.
        Err(_) => ["activity", "alarm", "alert", "attention", "error", "newMessage"].contains(&v.trim()).then(String::new),
    }
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let mut at = 0;
    loop {
        let i = at + tag[at..].find(name)?;
        at = i + name.len();
        let Some(v) = tag[at..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        if !tag[..i].ends_with(char::is_whitespace) {
            continue;
        }
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let v = &v[1..];
        return Some(plain(&v[..v.find(q)?]));
    }
}
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').unwrap_or(0);
        let c = match rest.get(1..end).unwrap_or("") {
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        // Whatever it is instead stays as it is.
        out.push(c.unwrap_or('&'));
        rest = &rest[if c.is_some() { end + 1 } else { 1 }..];
    }
    out + rest
}
/// `C:\…` or `file:///C:/…`. Whatever would have to be fetched is left alone.
fn file(src: &str) -> Option<String> {
    let p = match src.get(..5) {
        Some(f) if f.eq_ignore_ascii_case("file:") => decode(src[5..].trim_start_matches('/')),
        _ => src.to_string(),
    };
    let p = p.replace('/', "\\");
    let b = p.as_bytes();
    (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\').then_some(p)
}
pub(crate) fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether an app says in the title of its window which conversation is open.
pub fn names_conversations(id: &str) -> bool {
    id.to_lowercase().ends_with(".slack")
}
/// Whether a notification is about the conversation a window has open, as "general (Channel) - Work - Slack" does. In doubt it
/// is not: one that stays does less harm than one that nobody has read.
pub fn about(window: &str, title: &str, body: &str) -> bool {
    let plain = |s: &str| s.to_lowercase().trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end().to_string();
    // The name can have what ends it in itself, so the notification may say where that is.
    let (window, title) = (plain(window), plain(title));
    let ends = |rest: &str| rest.is_empty() || [" (", " - ", " | "].iter().any(|e| rest.starts_with(e));
    if !title.is_empty() && window.strip_prefix(&title).is_some_and(ends) {
        return true;
    }
    let end = [" (", " - ", " | "].iter().filter_map(|e| window.find(e)).min().unwrap_or(window.len());
    let name = &window[..end];
    let inside = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
    let within = |text: &str, name: &str| text.match_indices(name).any(|(i, _)| !text[..i].ends_with(inside) && !text[i + name.len()..].starts_with(inside));
    // Who writes comes before the text. That alone does not say where.
    name.chars().count() > 1 && (within(&title, name) || within(&body.to_lowercase(), &format!("#{name}")))
}

/// How much is unread in a web app that says so at the beginning or the end of its title, such as "(3) Inbox" or "Chat (3)".
pub fn unread_in_title(title: &str) -> Option<String> {
    let t = title.trim();
    let first = t.strip_prefix('(').and_then(|t| t.split_once(')')).map(|t| t.0);
    let last = t.strip_suffix(')').and_then(|t| t.rsplit_once('(')).map(|t| t.1);
    let number = |s: &&str| !s.is_empty() && s.len() <= 4 && s.trim_end_matches('+').bytes().all(|b| b.is_ascii_digit());
    // Slack writes "general (Channel) - Work - 2 new items - Slack".
    let items = t.split(" - ").filter_map(|p| p.strip_suffix(" new items").or_else(|| p.strip_suffix(" new item"))).next();
    first.into_iter().chain(last).chain(items).find(number).and_then(badge_says)
}

/// The same for the badge of an app. Discord names the picture it shows instead of the number on it, and counts those from 0:
/// "1 notifications" is a 2, and the last one, 9, is "9+".
pub fn badge_of(app: &str, text: &str) -> Option<String> {
    let picture = text.trim().strip_suffix(" notifications").filter(|_| app.to_lowercase().contains("discord"));
    match picture.and_then(|n| n.parse::<u32>().ok()) {
        Some(n @ 0..=8) => Some((n + 1).to_string()),
        Some(_) => Some("9+".into()),
        None => badge_says(text),
    }
}
/// Is that button of the taskbar the one of an app? Windows calls it "Chat - 2 running windows", or like its window.
pub fn is_button_of(button: &str, app: &str) -> bool {
    let (button, app) = (button.trim().to_lowercase(), app.trim().to_lowercase());
    let parted = |rest: &str| rest.is_empty() || [" - ", " \u{2013} ", ": "].iter().any(|p| rest.starts_with(p));
    !app.is_empty() && (button.strip_prefix(&app).is_some_and(parted) || [" - ", " \u{2013} "].iter().any(|p| button.ends_with(&format!("{p}{app}"))))
}
/// What to write on a badge that a program describes in words, such as "8 notifications". Empty for one without a number.
pub fn badge_says(text: &str) -> Option<String> {
    let text = text.trim();
    let from = text.find(|c: char| c.is_ascii_digit());
    let digits: String = from.map_or("", |i| &text[i..]).chars().take_while(char::is_ascii_digit).collect();
    match digits.parse::<u64>() {
        // "No notifications" goes with no badge at all.
        _ if text.is_empty() || from.is_none() && text.to_lowercase().starts_with("no ") => None,
        Ok(0) => None,
        Ok(n @ 1..=99) => Some(n.to_string()),
        Ok(_) => Some("99+".into()),
        Err(_) => Some(String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_says_how_much_is_unread() {
        let all = [
            "(3) Inbox",
            "general (Channel) - Work - Slack (1)",
            "general (Channel) - Slack",
            "Year (20261)",
            "(0) Chat",
            "(12+) Chat",
            "()",
            "general (Channel) - Work - 2 new items - Slack",
            "some new item - Shop",
        ];
        assert_eq!(all.map(unread_in_title), [Some("3".into()), Some("1".into()), None, None, None, Some("12".into()), None, Some("2".into()), None]);
    }
    #[test]
    fn discord_counts_from_nothing() {
        let is = |t: &str| badge_of("com.squirrel.Discord.Discord", t);
        assert_eq!(["0 notifications", "1 notifications", "8 notifications", "9 notifications"].map(is), ["1", "2", "9", "9+"].map(|t| Some(t.to_string())));
        assert_eq!([is("Unread messages"), is("No Notifications"), is("")], [Some(String::new()), None, None]);
        assert_eq!(badge_of("com.squirrel.slack.slack", "1 notifications"), Some("1".into()));
    }
    #[test]
    fn a_button_belongs_to_its_app() {
        for b in ["Discord", "Discord - 1 running window", "Discord \u{2013} po\u{10d}et spu\u{161}t\u{11b}n\u{fd}ch oken: 1", "#general | Work - Discord"] {
            assert!(is_button_of(b, "Discord"), "{b}");
        }
        for b in ["Discord Canary - 1 running window", "Discordant", "My Discord", ""] {
            assert!(!is_button_of(b, "Discord"), "{b}");
        }
        assert!(!is_button_of("Discord", ""));
    }
    #[test]
    fn a_badge_in_words() {
        let is = |t: &str| badge_says(t);
        assert_eq!([is("8 notifications"), is("Unread: 12"), is("120 new")], [Some("8".into()), Some("12".into()), Some("99+".into())]);
        assert_eq!([is("Unread messages"), is(" "), is("0 new")], [Some(String::new()), None, None]);
    }
    #[test]
    fn only_the_open_conversation_is_read() {
        let open = "trading_only_for_traders (Channel) - Work - Slack";
        for title in ["trading_only_for_traders", "#trading_only_for_traders", "New message in #trading_only_for_traders"] {
            assert!(about(open, title, "Jan: hello"), "{title}");
        }
        assert!(about(&format!("! {open}"), "#Trading_only_for_traders", ""), "with a mark for what is unread");
        assert!(about(open, "Work", "#trading_only_for_traders: hello"));
        for (title, body) in [("trading", ""), ("trading_only_for_traders-2", ""), ("my-trading_only_for_traders", ""), ("TL Dashboard", "Jan: see trading_only_for_traders"), ("Work", ""), ("", "")] {
            assert!(!about(open, title, body), "{title}");
        }
        assert!(about("Jan Novák (DM) - Work - Slack", "Jan Novák", "hello"));
        assert!(!about("Jan Novák (DM) - Work - Slack", "TL Dashboard", "Jan Novák: hello"), "he wrote it somewhere else");
        assert!(about("Q1 - plan (Channel) - Work - Slack", "Q1 - plan", ""));
        assert!(!about("", "x", "") && !about("Slack", "general", ""));
        assert!(names_conversations("com.squirrel.slack.slack") && !names_conversations("Some.App"));
    }
    #[test]
    fn comments_are_not_visible_notification_text() {
        let xml = "<toast><visual><binding template=\"ToastGeneric\"><!-- <text>not visible</text> --><text>Real message</text><!-- </visual> --><text>Second line</text></binding></visual></toast>";
        assert_eq!(lines(xml, &[]), ["Real message", "Second line"]);
        let xml = "<toast><visual><binding><?data <text>not visible</text>?><!-- <text placement='attribution'>false source</text> --><text><![CDATA[Real <text>]]></text><text placement='attribution'>actual source</text></binding></visual></toast>";
        assert_eq!(lines(xml, &[]), ["Real <text>"]);
        assert_eq!(source(xml, &[]).as_deref(), Some("actual source"));
    }
    #[test]
    fn names_those_who_wrote_the_most() {
        assert_eq!(callers(&["Chat", "Mail", "Mail", "Shop", "News", "Mail"]), "Mail 3 · Chat · Shop");
        assert_eq!(callers(&[]), "");
    }
    #[test]
    fn puts_those_of_one_sender_together() {
        assert_eq!(groups(&["mail", "build", "mail", "build", "build", "clock"]), [vec![0, 2], vec![1, 3, 4], vec![5]]);
        assert!(groups::<&str>(&[]).is_empty());
    }
    #[test]
    fn finds_the_large_picture() {
        let xml = r#"<toast><visual><binding><image placement="appLogoOverride" src="C:\a\face.png"/><image src="https://example.org/x.png"/><image placement="hero" src="file:///C:/b/photo%201.png"/></binding></visual></toast>"#;
        assert_eq!(picture(xml).as_deref(), Some(r"C:\b\photo 1.png"));
        assert_eq!(picture(r#"<image placement="appLogoOverride" src="C:\a.png"/>"#), None);
    }
    #[test]
    fn knows_what_waits_for_an_answer() {
        for x in ["<toast scenario='alarm'>", r#"<toast launch="a>b" scenario="incomingCall"><visual/></toast>"#, "<toast scenario = 'Reminder'/>"] {
            assert!(asks(x), "{x}");
        }
        for x in ["", "<toast", "<toast>", "<toast scenario='default'>", "<toast scenario='urgent'>", "<toasts scenario='alarm'>", "<toast><text scenario='alarm'/></toast>"] {
            assert!(!asks(x), "{x}");
        }
    }
    #[test]
    fn badges() {
        for (xml, text) in [(r#"<badge value="7"/>"#, "7"), (r#"<?xml version="1.0"?><badge version='1' value='250' />"#, "99+"), (r#"<badge value="newMessage"/>"#, "")] {
            assert_eq!(badge(xml).as_deref(), Some(text));
        }
        for none in [r#"<badge value="0"/>"#, r#"<badge value="none"/>"#, r#"<badge value="available"/>"#, "<badge/>", "<badge", "", r#"<toast value="3"/>"#] {
            assert_eq!(badge(none), None, "{none}");
        }
    }
    #[test]
    fn reads_the_words() {
        let xml = &r#"<toast launch="a>b"><visual><binding template="ToastGeneric"><text hint-maxLines="1"> Ola &amp; Jan </text><text/><text></text>
            <image src="x"/><group><subgroup><text id='2' lang="a>b">1 &lt; 2 &#380;&#x142;&nbsp;</text></subgroup></group><text><![CDATA[a & b]]></text><text>c{end}d</text></binding></visual>
            <actions><input id="r" type="text"/><action content="x"/><text>no</text></actions></toast>"#
            .replace("{end}", "\r\n");
        assert_eq!(lines(xml, &[]), ["Ola & Jan", "1 < 2 żł&nbsp;", "a & b", "c\nd"]);
        for x in ["", "<text", "<text>", "<text>ą", "<texts>a</texts>", "<text a=\"", "<toast><visual/></toast>", "&", "<text>&</text"] {
            assert!(lines(x, &[]).iter().all(|l| l == "&"), "{x}");
        }
    }
    /// As Chromium writes them.
    #[test]
    fn keeps_the_website_apart_from_the_message() {
        let of =
            |site: &str| format!(r#"<toast><visual><binding template="ToastGeneric"><text>Instagram</text><text>Yoo</text><text placement="Attribution">{site}</text></binding></visual></toast>"#);
        assert_eq!(lines(&of("www.instagram.com"), &[]), ["Instagram", "Yoo"]);
        assert_eq!(source(&of("www.instagram.com"), &[]).as_deref(), Some("instagram.com"));
        assert_eq!(source(&of("example.com:8080"), &[]).as_deref(), Some("example.com:8080"));
        assert_eq!(source(&of(""), &[]), None);
        // Other programs name a source this way too.
        let sms = "<text placement = 'Attribution'>Via SMS</text><text>a</text>";
        assert_eq!((lines(sms, &[]), source(sms, &[]).as_deref()), (vec!["a".to_string()], Some("Via SMS")));
        assert_eq!(lines(r#"<text hint-placement="attribution">a</text><text placement="">b</text>"#, &[]), ["a", "b"]);
        // What a website writes itself is no source.
        assert_eq!(source("<toast><visual><text>a</text><text>placement=\"attribution\"</text></visual></toast>", &[]), None);
    }
    #[test]
    fn literal_tags_do_not_end_a_notification() {
        let xml = "<visual><text>A &amp; <![CDATA[</text> &amp; </visual>]]> B</text><text>Next</text></visual><text>Action</text>";
        assert_eq!(lines(xml, &[]), ["A & </text> &amp; </visual> B", "Next"]);
        assert_eq!(lines("<text>One<!-- two --> three</text>", &[]), ["One three"]);
        assert_eq!(lines("<text>One <b>two</b></text><text>Next</text>", &[]), ["One two", "Next"]);
        assert!(lines("<text><![CDATA[unfinished</text>", &[]).is_empty());
    }
    #[test]
    fn puts_the_values_in() {
        let of = |words: &[&str]| words.iter().map(|w| format!("<text>{w}</text>")).collect::<String>();
        let values = [("title", "Ola & {body}"), ("body", " 1 &lt; 2\r\n3 "), ("none", "")].map(|(k, v)| (k.to_string(), v.to_string()));
        // They are not XML, and nothing in them is a name again.
        assert_eq!(lines(&of(&["{title}", " {body} ", "{none}"]), &values), ["Ola & {body}", "1 &lt; 2\n3"]);
        // Braces that somebody wrote stay.
        let own = ["{other}", "{Title}", "a {title}", "{}", "{", "}"];
        assert_eq!(lines(&of(&own), &values), own);
        assert_eq!(lines(&of(&["{title}"]), &[]), ["{title}"]);
        assert_eq!(source(r#"<text placement="attribution">{title}</text>"#, &values).as_deref(), Some("Ola & {body}"));
    }
    #[test]
    fn finds_who_wrote() {
        let f = |p: &str, round| Some(Face { path: p.into(), round });
        assert_eq!(face(r#"<toast><image placement="hero" src="C:\a.png"/><image placement="appLogoOverride" hint-crop="circle" src="C:\b &amp; c.png"/></toast>"#), f(r"C:\b & c.png", true));
        assert_eq!(face("<image src='file:///C%3A%5CTemp%5Cz%C4%85b.png' placement = 'appLogoOverride'/>"), f(r"C:\Temp\ząb.png", false));
        assert_eq!(face(r#"<image id="1" placement="appLogoOverride" src="C:\Temp/x"/>"#), f(r"C:\Temp\x", false));
        assert_eq!(face(r#"<image alt="Ola > Jan" placement="appLogoOverride" src="C:\x.png"/>"#), f(r"C:\x.png", false));
    }
    #[test]
    fn finds_where_a_click_leads() {
        let to = |l: &str| Some(Click::Open(l.to_string()));
        assert_eq!(click(r#"<toast activationType="protocol" launch="ms-settings:printers"><visual/></toast>"#), to("ms-settings:printers"));
        assert_eq!(click("<?xml version='1.0'?><toast launch='https://example.com/?a=1&amp;b=>' scenario='reminder' activationType = 'Protocol'/>"), to("https://example.com/?a=1&b=>"));
        for x in [
            "",
            "<toast",
            "<toast>",
            "<toasts activationType=\"protocol\" launch=\"a-b:c\"/>",
            r#"<toast activationType="protocol"/>"#,
            r#"<toast activationType="foreground" launch=""/>"#,
            r#"<toast activationType="system" launch="dismiss"/>"#,
            // A button leads somewhere else than the notification.
            r#"<toast><actions><action activationType="protocol" launch="ms-settings:printers"/></actions></toast>"#,
            // Nothing that would start a program or open a file.
            r#"<toast activationType="protocol" launch=""/>"#,
            r#"<toast activationType="protocol" launch="calc.exe"/>"#,
            r#"<toast activationType="protocol" launch="C:\Windows\notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="\\server\a.exe"/>"#,
            r#"<toast activationType="protocol" launch="File:///C:/Windows/notepad.exe"/>"#,
            r#"<toast activationType="protocol" launch="shell:AppsFolder\x"/>"#,
            r#"<toast activationType="protocol" launch="search-ms:query=a&amp;crumb=location:\\server\b"/>"#,
            r#"<toast activationType="protocol" launch="Search:query=a"/>"#,
            r#"<toast activationType="protocol" launch="ms-msdt:/id PCWDiagnostic"/>"#,
            r#"<toast activationType="protocol" launch=" ms-settings:printers"/>"#,
            r#"<toast activationType="protocol" launch="1a:b"/>"#,
        ] {
            assert_eq!(click(x), None, "{x}");
        }
        // Only the program itself knows what this means.
        let tell = |l: &str| Some(Click::Tell(l.to_string()));
        assert_eq!(click(r#"<toast launch="ms-settings:printers"/>"#), tell("ms-settings:printers"));
        assert_eq!(click(r#"<toast activationType="Foreground" launch="action=open&amp;chat=7"/>"#), tell("action=open&chat=7"));
    }
    #[test]
    fn a_name_will_do_when_nothing_is_said_about_clicks() {
        let named = |xml, tag| click_named(xml, tag);
        assert_eq!(named("<toast><visual/></toast>", "7c1e-4b"), Some(Click::Named("7c1e-4b".into())));
        assert_eq!(named(r#"<toast launch=""/>"#, "a"), Some(Click::Named("a".into())));
        assert_eq!(named(r#"<toast launch="chat=7"/>"#, "a"), Some(Click::Tell("chat=7".into())));
        for (xml, tag) in [("<toast/>", ""), ("<toast/>", "a&type=reply"), ("<toast/>", "a=b"), ("", "a"), (r#"<toast activationType="protocol" launch="calc.exe"/>"#, "a")] {
            assert_eq!(named(xml, tag), None, "{xml} {tag}");
        }
        assert_eq!(tag_words("n#https://a.b#07").as_deref(), Some("type=click&tag=n#https://a.b#07"));
    }
    #[test]
    fn finds_who_hears_a_click() {
        let m = r#"<Package><Applications><Application Id="Other" Executable="o.exe"><uap:VisualElements/></Application>
            <Application Id="App" Executable="a.exe"><Extensions><desktop:Extension Category="windows.toastNotificationActivation">
            <desktop:ToastNotificationActivation ToastActivatorCLSID="849d5497-0c74-4be8-a4e0-6f1b2a4f2c11"/></desktop:Extension></Extensions></Application></Applications></Package>"#;
        assert_eq!(listener(m, "App").as_deref(), Some("849d5497-0c74-4be8-a4e0-6f1b2a4f2c11"));
        assert_eq!(listener(m, "Third"), None);
        assert_eq!(listener("<Application Id=\"App\"/>", "App"), None);
        assert_eq!(listener("<Application Id=", "App"), None);
    }
    #[test]
    fn leads_to_the_session() {
        let app = "Claude_pzs8sxrjxfjjc!Claude";
        assert_eq!(session(app, "session-local_f2b0-1a").as_deref(), Some("claude://code/continue?session=local_f2b0-1a"));
        for g in ["", "session-", "session-local_", "session-other", "local_f2b0", "session-local_a&b=c", "session-local_a b", "session-local_ą"] {
            assert_eq!(session(app, g), None, "{g}");
        }
        assert_eq!(session(app, &format!("session-local_{}", "a".repeat(65))), None);
        assert_eq!(session("Other_app!App", "session-local_f2b0"), None);
    }
    #[test]
    fn leaves_the_rest_alone() {
        for x in [
            "",
            "<image",
            "<image >",
            r#"<image src="C:\a.png"/>"#,
            r#"<image placement="appLogoOverride" src="https://example.com/a.png"/>"#,
            r#"<image placement="appLogoOverride" src="ms-appx:///a.png"/>"#,
            r#"<image placement="appLogoOverride" src="\\server\a.png"/>"#,
            r#"<image placement="appLogoOverride" xsrc="C:\a.png"/>"#,
            "<image placement=\"appLogoOverride\" src=\"ą",
        ] {
            assert_eq!(face(x), None, "{x}");
        }
    }
}
